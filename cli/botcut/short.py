"""Cut one vertical highlight from the rough cut."""

from __future__ import annotations

import json
import os

from botcut.captions import subtitles_filter
from botcut.llm import ask

HIGHLIGHT_SCHEMA = {
    "type": "json_schema",
    "json_schema": {
        "name": "highlight",
        "strict": True,
        "schema": {
            "type": "object",
            "additionalProperties": False,
            "required": ["start_id", "end_id", "title"],
            "properties": {
                "start_id": {"type": "integer"},
                "end_id": {"type": "integer"},
                "title": {"type": "string"},
            },
        },
    },
}


def pick_highlight(utts: list[dict], *, intent: str = "") -> dict:
    if os.environ.get("BOTCUT_FAKE") == "1":
        ids = [int(utt["id"]) for utt in utts]
        if not ids:
            raise SystemExit("No utterances to highlight")
        chosen = ids[:3]
        return {"start_id": chosen[0], "end_id": chosen[-1], "title": "Fake highlight"}
    if not os.environ.get("XAI_API_KEY"):
        raise SystemExit("XAI_API_KEY is not set")
    return ask(
        [
            {
                "role": "system",
                "content": (
                    "You are cutting one vertical 9:16 social highlight (30-60s) from these kept takes. "
                    "Choose a single contiguous range with: "
                    "(1) an immediate hook in the first 3 seconds (a bold claim, surprising insight, tension, or question — never a greeting or setup), "
                    "(2) high retention and clear momentum throughout with no dead meandering, "
                    "(3) a self-contained payoff or punchline that makes sense without prior context, and "
                    "(4) strong alignment with the video's intent when given. "
                    "Return a start id, an end id, and a punchy title (<=60 chars). Never return timestamps."
                ),
            },
            {"role": "user", "content": _user_message(utts, intent=intent)},
        ],
        HIGHLIGHT_SCHEMA,
        what="a highlight",
        parse=lambda parsed: {
            "start_id": int(parsed["start_id"]),
            "end_id": int(parsed["end_id"]),
            "title": str(parsed["title"]).strip(),
        },
    )


def kept_on_cut(utts: list[dict], segments: list[dict]) -> list[dict]:
    kept = []
    for utt in utts:
        for seg in segments:
            if int(seg["clip"]) != int(utt["clip"]):
                continue
            if float(utt["start"]) < float(seg["end"]) and float(utt["end"]) > float(seg["start"]):
                kept.append(utt)
                break
    return kept


def highlight_span(
    segments: list[dict],
    words_by_clip: list[list[dict]],
    utts: list[dict],
    start_id: int,
    end_id: int,
) -> tuple[float, float]:
    lo, hi = sorted((int(start_id), int(end_id)))
    chosen = [utt for utt in utts if lo <= int(utt["id"]) <= hi]
    if not chosen:
        raise SystemExit(f"Highlight ids {lo}..{hi} match no utterances")
    spans: list[tuple[float, float]] = []
    # The line the movie opens on plays at the very start, away from its place.
    # A highlight that names it would otherwise run from there to its last line.
    opening: list[tuple[float, float]] = []
    timeline = 0.0
    for seg in segments:
        found = opening if seg.get("hook") else spans
        seg_start = float(seg["start"])
        seg_end = float(seg["end"])
        length = max(0.0, seg_end - seg_start)
        clip = int(seg["clip"])
        words = words_by_clip[clip] if 0 <= clip < len(words_by_clip) else []
        overlapping = [
            utt
            for utt in chosen
            if int(utt["clip"]) == clip
            and float(utt["start"]) < seg_end
            and float(utt["end"]) > seg_start
        ]
        for word in words:
            wstart = float(word["start"])
            if not (seg_start <= wstart < seg_end):
                continue
            if not any(float(utt["start"]) <= wstart < float(utt["end"]) for utt in overlapping):
                continue
            mapped_start = timeline + (wstart - seg_start)
            mapped_end = min(timeline + length, timeline + (float(word["end"]) - seg_start))
            if mapped_end < mapped_start:
                mapped_end = mapped_start
            found.append((mapped_start, mapped_end))
        timeline += length
    spans = spans or opening
    if not spans:
        raise SystemExit(f"Highlight ids {lo}..{hi} have no words on the rough cut")
    return spans[0][0], spans[-1][1]


def needs_crop(width: int, height: int) -> bool:
    if width <= 0 or height <= 0:
        raise SystemExit("Rough cut has no video size")
    # Already 9:16 or taller: scale only. Wider frames get a center crop.
    return (height / width) < (16 / 9)


def short_args(
    start: float,
    duration: float,
    width: int,
    height: int,
    srt_name: str = "short.srt",
    encoder: str = "x264",
    device: str | None = None,
    center: float | None = None,
) -> list[str]:
    """`center` is where the speaker is across the frame, 0 to 1. The crop follows it."""
    if encoder not in ("x264", "vaapi"):
        raise SystemExit(f"Unknown encoder {encoder}")
    if encoder == "vaapi" and not device:
        raise SystemExit("VA-API encode needs a device")
    filters = []
    if needs_crop(width, height):
        crop_w = int(height * 9 / 16) // 2 * 2
        if center is None:
            filters.append(f"crop={crop_w}:{height}")
        else:
            from botcut.frame import vertical_left

            filters.append(f"crop={crop_w}:{height}:{vertical_left(width, height, center)}:0")
    filters.append("scale=1080:1920")
    if srt_name.lower().endswith(".ass"):
        filters.append(f"ass={srt_name}")
    else:
        filters.append(subtitles_filter(srt_name))
    video_filter = ",".join(filters)
    if encoder == "vaapi":
        # No crop_vaapi in this ffmpeg. Download, crop, draw, then upload.
        video_filter = f"hwdownload,format=nv12,{video_filter},format=nv12,hwupload"
        return [
            "-y",
            "-init_hw_device",
            f"vaapi=va:{device}",
            "-filter_hw_device",
            "va",
            "-hwaccel",
            "vaapi",
            "-hwaccel_device",
            str(device),
            "-hwaccel_output_format",
            "vaapi",
            "-ss",
            f"{start:.3f}",
            "-i",
            "rough_cut.mp4",
            "-t",
            f"{duration:.3f}",
            "-vf",
            video_filter,
            "-c:v",
            "h264_vaapi",
            "-qp",
            "20",
            "-c:a",
            "aac",
            "-movflags",
            "+faststart",
            "short.mp4",
        ]
    return [
        "-y",
        "-ss",
        f"{start:.3f}",
        "-i",
        "rough_cut.mp4",
        "-t",
        f"{duration:.3f}",
        "-vf",
        video_filter,
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "18",
        "-c:a",
        "aac",
        "-movflags",
        "+faststart",
        "short.mp4",
    ]


def _user_message(utts: list[dict], *, intent: str = "") -> str:
    lines = []
    if intent and str(intent).strip():
        lines.append(f"Video intent: {str(intent).strip()}")
    lines.extend(
        [
            "Pick one contiguous id range of about 30 to 60 seconds and a title of at most 60 characters.",
            "If nothing fits that length, still return the best contiguous range.",
            "",
        ]
    )
    for utt in utts:
        lines.append(f"[{utt['id']}] ({utt['start']:.2f}-{utt['end']:.2f}) {utt['text']}")
    return "\n".join(lines)

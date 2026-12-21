"""Reuse the approved Stop and share-ended states for a closing window."""

from voice_figcraft import link, node, save, walk


def rule(key, board, copy):
    item = node(key)
    assert node(item["parent"])["name"] == board
    item.update(name=copy, characters=copy)


rule(
    165961,
    "Change source privately",
    "Pause on minimize or access loss. End the share if the window closes, even after an automatic pause. During Pause or Change source, keep the share paused and let the sender choose a replacement.",
)
rule(
    289144,
    "Share privately",
    "Keep Pause and Stop one click away. Closing a live window stops sharing. Clear stale pictures on stop, switch or pause. Resume only on request. Restore alerts on stop without replaying them.",
)
rule(
    486754,
    "First picture and recovery",
    "If startup fails, offer Try again while the share exists. On share end, remove its picture and sound immediately. Keep other shares and voice. Return to people after the last share.",
)

flows = node(1)["flows"]
for size, live, sender, stopped, playing, viewer, ended in (
    ("desktop", 265983, 266284, 263989, 461530, 461799, 460595),
    ("compact", 270247, 270325, 269180, 461916, 461969, 460921),
):
    for start, label, name, finish, state in (
        (live, sender, "Alex (you)", stopped, "Broadcast · Stopped"),
        (playing, viewer, "Mina", ended, "Ended before first picture"),
    ):
        assert node(finish)["name"] == f"{state} · {size}"
        assert node(label)["name"] == name and node(label) in walk(node(start))
        if not node(label).get("interactions"):
            link(node(label), node(finish))
        assert node(label)["interactions"][0]["actions"][0]["dest"] == finish
    if not any(flow["start"] == live for flow in flows):
        flows.append(dict(start=live, name=f"Window closes · {size}",
                          description="Select Alex (you) to simulate closing the shared window."))
    next(f for f in flows if f["start"] == playing)["description"] = (
        "Select Mina above the picture to simulate her closing the shared window."
    )
    next(f for f in flows if f["name"] == f"Window · Closed · {size}")["description"] = (
        "Studio closed during a deliberate pause. Choose another source or stop."
    )

save()

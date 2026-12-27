#!/usr/bin/env python3
"""Brings the SD card image and a folder up to date with each other. Usage: sync-card.py IMAGE DIR

What is new or changed on one side is copied to the other. A file changed on both is kept twice.
Nothing is deleted, and what was deleted on one side is not brought back while the other side
leaves it alone. Hidden files, such as the recycle bin, stay where they are.

What each side held last time is remembered beside the image, in IMAGE.sync.json.
"""
import filecmp
import json
import os
import re
import subprocess
import sys
import tempfile

LINE = re.compile(r"^(.{8}) (.{3}) +(<DIR>|\d+) +(\d{4}-\d\d-\d\d) +(\d+:\d\d)(?:  (.*\S))?\s*$")
ENV = dict(os.environ, LC_ALL="C.UTF-8")


def mtools(*args):
    done = subprocess.run(args, env=ENV, capture_output=True, encoding="utf-8", errors="replace")
    if done.returncode:
        raise OSError(done.stderr.strip() or f"{args[0]} failed")
    return done.stdout


def on_card(path):
    """The name mtools takes for `path`, with what it would read as a pattern escaped."""
    return "::/" + re.sub(r"([\[\]*?])", r"\\\1", path)


def card_listing(image):
    """Every path on the card: None for a folder, else its size and time."""
    found, folder = {}, ""
    for line in mtools("mdir", "-/", "-i", image, "::/").splitlines():
        if line.startswith("Directory for ::/"):
            folder = line[len("Directory for ::/"):].strip("/")
            continue
        entry = LINE.match(line)
        if not entry:
            continue
        short, extension, size, day, time, long = entry.groups()
        name = long or ".".join(filter(None, (short.strip(), extension.strip())))
        path = f"{folder}/{name}" if folder else name
        if not any(part.startswith(".") for part in path.split("/")):
            found[path] = None if size == "<DIR>" else [int(size), f"{day} {time}"]
    return found


def folder_listing(root):
    found = {}
    for folder, folders, files in os.walk(root):
        folders[:] = [name for name in folders if not name.startswith(".")]
        inside = os.path.relpath(folder, root).replace(os.sep, "/")
        prefix = "" if inside == "." else inside + "/"
        for name in folders:
            found[prefix + name] = None
        for name in files:
            if not name.startswith("."):
                stat = os.stat(os.path.join(folder, name))
                found[prefix + name] = [stat.st_size, stat.st_mtime_ns]
    return found


def another_name(path, taken):
    stem, extension = os.path.splitext(path)
    name, number = f"{stem} (from card){extension}", 2
    while name in taken:
        name, number = f"{stem} (from card {number}){extension}", number + 1
    return name


class Sync:
    def __init__(self, image, root):
        self.image, self.root = image, root

    def local(self, path):
        return os.path.join(self.root, *path.split("/"))

    def put(self, path, source=None):
        mtools("mcopy", "-o", "-m", "-i", self.image, source or self.local(path), "::/" + path)
        print(f"  to the card: {path}")

    def take(self, path, target):
        """Copies from the card, leaving `target` whole if stopped part way."""
        os.makedirs(os.path.dirname(target), exist_ok=True)
        with tempfile.TemporaryDirectory(dir=os.path.dirname(target), prefix=".sync") as scratch:
            part = os.path.join(scratch, "part")
            mtools("mcopy", "-m", "-i", self.image, on_card(path), part)
            os.replace(part, target)

    def reconcile(self, path, changed_here, changed_there):
        """A file on both sides, at least one of which changed."""
        with tempfile.TemporaryDirectory() as scratch:
            theirs = os.path.join(scratch, "theirs")
            if changed_there:
                self.take(path, theirs)
                if filecmp.cmp(theirs, self.local(path), shallow=False):
                    return
            if not changed_there:
                self.put(path)
            elif not changed_here:
                self.take(path, self.local(path))
                print(f"  from the card: {path}")
            else:
                kept = another_name(path, self.taken)
                self.take(path, self.local(kept))
                self.put(kept)
                self.put(path)
                print(f"  changed on both sides, so both are kept: {path}")

    def run(self, before):
        card, folder = card_listing(self.image), folder_listing(self.root)
        self.taken = set(card) | set(folder)
        failed = set()
        # Folders before what is in them.
        for path in sorted(self.taken):
            here, there = path in folder, path in card
            old = before.get(path, {})
            changed_here = here and ("folder" not in old or old["folder"] != folder[path])
            changed_there = there and ("card" not in old or old["card"] != card[path])
            try:
                if here and there:
                    if (folder[path] is None) != (card[path] is None):
                        print(f"  a file on one side and a folder on the other: {path}")
                    elif folder[path] is not None and (changed_here or changed_there):
                        self.reconcile(path, changed_here, changed_there)
                elif here and changed_here:
                    if folder[path] is None:
                        mtools("mmd", "-i", self.image, "::/" + path)
                    else:
                        self.put(path)
                elif there and changed_there:
                    if card[path] is None:
                        os.makedirs(self.local(path), exist_ok=True)
                    else:
                        self.take(path, self.local(path))
                        print(f"  from the card: {path}")
            except OSError as error:
                print(f"[WARN] not synced: {path}: {error}")
                failed.add(path)

        card, folder = card_listing(self.image), folder_listing(self.root)
        after = {}
        for path in set(card) | set(folder) | set(before):
            if path in failed:
                # As it was, so that it is tried again.
                after[path] = before.get(path, {})
                continue
            old = before.get(path, {})
            entry = {}
            # What is gone from one side is remembered, so that it is not brought back.
            for side, listing in (("card", card), ("folder", folder)):
                if path in listing:
                    entry[side] = listing[path]
                elif side in old and (path in card or path in folder):
                    entry[side] = old[side]
            if entry:
                after[path] = entry
        return after


def main():
    image, root = sys.argv[1:]
    record = image + ".sync.json"
    try:
        with open(record, encoding="utf-8") as file:
            before = json.load(file)
    except (OSError, ValueError):
        before = {}
    os.makedirs(root, exist_ok=True)
    after = Sync(image, root).run(before)
    with open(record + ".new", "w", encoding="utf-8") as file:
        json.dump(after, file, ensure_ascii=False)
    os.replace(record + ".new", record)


if __name__ == "__main__":
    main()

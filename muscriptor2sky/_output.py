"""Shared no-clobber policy for sheet, MIDI and PNG exports."""
import os
from contextlib import contextmanager
from pathlib import Path
from tempfile import NamedTemporaryFile


@contextmanager
def output_file(path, *, source=None, force=False):
    target = Path(path)
    if source and target.exists() and Path(source).exists() and target.samefile(source):
        raise ValueError("输出不能覆盖输入文件 %s" % source)
    if force:
        # Publish only a complete file. A failed render leaves the old file intact.
        stream = NamedTemporaryFile(dir=target.parent, delete=False)
        temp = Path(stream.name)
        try:
            with stream:
                yield stream
            os.replace(temp, target)
        finally:
            temp.unlink(missing_ok=True)
        return
    try:
        stream = target.open("xb")
    except FileExistsError as exc:
        raise FileExistsError("输出已存在 %s，请改名或使用 --force" % target) from exc
    try:
        with stream:
            yield stream
    except BaseException:
        target.unlink(missing_ok=True)
        raise

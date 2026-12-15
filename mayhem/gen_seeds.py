#!/usr/bin/env python3
"""Regenerates the committed seeds / KAT fixtures (Mongo wire frames and BSON documents).

Run from the repo root: python3 mayhem/gen_seeds.py. Output is deterministic.
"""
import os
import struct


def cstr(s):
    return s.encode() + b"\0"


def elem(name, v):
    if isinstance(v, bool):
        return b"\x08" + cstr(name) + (b"\x01" if v else b"\x00")
    if isinstance(v, int):
        if -(2**31) <= v < 2**31:
            return b"\x10" + cstr(name) + struct.pack("<i", v)
        return b"\x12" + cstr(name) + struct.pack("<q", v)
    if isinstance(v, float):
        return b"\x01" + cstr(name) + struct.pack("<d", v)
    if isinstance(v, str):
        b = v.encode() + b"\0"
        return b"\x02" + cstr(name) + struct.pack("<i", len(b)) + b
    if isinstance(v, bytes):
        return b"\x05" + cstr(name) + struct.pack("<i", len(v)) + b"\x00" + v
    if v is None:
        return b"\x0a" + cstr(name)
    if isinstance(v, list):
        return b"\x04" + cstr(name) + doc({str(i): x for i, x in enumerate(v)})
    if isinstance(v, dict):
        return b"\x03" + cstr(name) + doc(v)
    raise TypeError(v)


def doc(d):
    body = b"".join(elem(k, v) for k, v in d.items()) + b"\0"
    return struct.pack("<i", len(body) + 4) + body


def frame(op, body, req_id=7):
    return struct.pack("<iiii", 16 + len(body), req_id, 0, op) + body


def op_msg(cmd, seq=None, flags=0):
    body = struct.pack("<I", flags) + b"\x00" + doc(cmd)
    if seq:
        ident, docs = seq
        payload = cstr(ident) + b"".join(doc(x) for x in docs)
        body += b"\x01" + struct.pack("<i", len(payload) + 4) + payload
    return frame(2013, body)


def op_query(ns, q):
    body = struct.pack("<i", 0) + cstr(ns) + struct.pack("<ii", 0, -1) + doc(q)
    return frame(2004, body)


def op_insert(ns, docs):
    body = struct.pack("<i", 0) + cstr(ns) + b"".join(doc(x) for x in docs)
    return frame(2002, body)


PARSE = {
    "find": op_msg({"find": "coll", "filter": {"a": 1, "b": {"$gt": 5}}, "limit": 3, "$db": "testdb"}),
    "insert_seq": op_msg({"insert": "people", "ordered": True, "$db": "app"},
                         ("documents", [{"_id": 1, "name": "ann"}, {"_id": 2, "name": "bob"}])),
    "aggregate": op_msg({"aggregate": "sales", "pipeline": [{"$match": {"x": 1}},
                         {"$group": {"_id": "$k", "s": {"$sum": "$v"}}}], "cursor": {},
                         "readConcern": {"level": "local"}, "$db": "shop"}),
    "update": op_msg({"update": "c", "updates": [{"q": {"a": 1}, "u": {"$set": {"b": 2}}}],
                      "writeConcern": {"w": 1, "j": True}, "$db": "d"}),
    "hello_more_to_come": op_msg({"hello": 1, "$db": "admin"}, flags=2),
    "legacy_query": op_query("admin.$cmd", {"isMaster": 1}),
    "legacy_insert": op_insert("db1.items", [{"k": 1}]),
    "sasl": op_msg({"saslStart": 1, "mechanism": "SCRAM-SHA-256", "payload": b"n,,n=user,r=abc",
                    "$db": "admin"}),
}

TEXT = {
    "mixed": doc({"s": "hello", "i": 42, "l": 2**40, "d": 1.5, "b": True, "n": None,
                  "arr": [1, "two", {"three": 3}], "bin": b"\x01\x02", "sub": {"x": {"y": "z"}}}),
    "cmd": doc({"find": "coll", "filter": {"a": 1}, "$db": "testdb"}),
}


def write(d, files):
    os.makedirs(d, exist_ok=True)
    for name, data in files.items():
        with open(os.path.join(d, name + ".bin"), "wb") as f:
            f.write(data)


write("mayhem/gw_parse_request/testsuite", PARSE)
write("mayhem/gw_bson_text/testsuite", {k: struct.pack("<H", 4096) + v for k, v in TEXT.items()})
write("mayhem/kat/fixtures", {"find": PARSE["find"], "insert_seq": PARSE["insert_seq"],
                              "legacy_query": PARSE["legacy_query"], "mixed": TEXT["mixed"]})

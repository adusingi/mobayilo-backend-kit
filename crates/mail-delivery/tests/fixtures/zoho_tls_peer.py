"""One-request owned TLS fixture for mail-delivery native tests."""

import argparse
import json
from pathlib import Path
import socket
import ssl
import time


def response(mode):
    if mode == "success":
        return 200, {
            "data": [{"code": "EM_104", "message": "OK"}],
            "message": "OK",
            "request_id": "req-owned-mail-delivery",
        }
    if mode == "malformed":
        return 200, {"data": [{"code": "EM_999"}], "request_id": "req-wrong"}
    if mode == "oversized":
        return 200, {"padding": "x" * (17 * 1024)}
    if mode == "server-error":
        return 503, {"message": "synthetic unavailable"}
    return 400, {"message": "synthetic rejection"}


def read_request(stream):
    data = b""
    while b"\r\n\r\n" not in data and len(data) <= 64 * 1024:
        chunk = stream.recv(4096)
        if not chunk:
            break
        data += chunk
    head, _, body = data.partition(b"\r\n\r\n")
    lines = head.decode("ascii").split("\r\n")
    method, target, _ = lines[0].split(" ", 2)
    headers = {}
    for line in lines[1:]:
        name, value = line.split(":", 1)
        headers[name.lower()] = value.strip()
    length = int(headers.get("content-length", "0"))
    while len(body) < length and len(body) <= 64 * 1024:
        body += stream.recv(min(4096, length - len(body)))
    return method, target, headers, body


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cert", required=True)
    parser.add_argument("--key", required=True)
    parser.add_argument("--log", required=True)
    parser.add_argument("--mode", required=True)
    parser.add_argument("--delay-ms", type=int, default=0)
    args = parser.parse_args()

    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(args.cert, args.key)
    listener = socket.socket()
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(5)
    print(listener.getsockname()[1], flush=True)
    record = {"tls": False, "requests": 0}
    try:
        raw, _ = listener.accept()
        raw.settimeout(5)
        try:
            with context.wrap_socket(raw, server_side=True) as stream:
                record["tls"] = True
                method, target, headers, body = read_request(stream)
                record.update(
                    {
                        "method": method,
                        "target": target,
                        "authorization": headers.get("authorization"),
                        "content_type": headers.get("content-type"),
                        "body": json.loads(body),
                        "requests": 1,
                    }
                )
                Path(args.log).write_text(json.dumps(record, separators=(",", ":")))
                if args.mode == "redirect":
                    reply = (
                        b"HTTP/1.1 302 Found\r\n"
                        b"Location: https://example.com/\r\n"
                        b"Content-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                else:
                    status, payload = response(args.mode)
                    encoded = json.dumps(payload, separators=(",", ":")).encode()
                    reply = (
                        b"HTTP/1.1 "
                        + str(status).encode()
                        + b" Synthetic\r\nContent-Type: application/json\r\nContent-Length: "
                        + str(len(encoded)).encode()
                        + b"\r\nConnection: close\r\n\r\n"
                        + encoded
                    )
                if args.delay_ms:
                    time.sleep(args.delay_ms / 1000)
                try:
                    stream.sendall(reply)
                except (BrokenPipeError, ssl.SSLError):
                    pass
        except ssl.SSLError:
            raw.close()
    except socket.timeout:
        pass
    finally:
        listener.close()
        Path(args.log).write_text(json.dumps(record, separators=(",", ":")))


if __name__ == "__main__":
    main()

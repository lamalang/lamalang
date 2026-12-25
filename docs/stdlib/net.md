# std::net

Low-level TCP sockets over `clib/net.c`. The functions live in the `net::` namespace.

```rust
import std::net::*;

int32 server = net::listen(8080);
int32 client = net::accept(server);

char buf[] = new char[](1024);
int32 n = net::read(client, buf, 1024);

str reply = "HTTP/1.1 200 OK\r\n\r\n";
net::write(client, reply, reply.len);

net::close(client);
net::close(server);
```

## API

| Function | Signature | Notes |
| --- | --- | --- |
| `listen` | `listen(port: int32) -> int32` | Binds and listens on `port`; returns a server descriptor (or a negative value on failure) |
| `connect` | `connect(host: str, port: int32) -> int32` | Connects to `host:port`; returns a client descriptor |
| `accept` | `accept(server_fd: int32) -> int32` | Accepts one connection and returns its descriptor |
| `read` | `read(fd: int32, buf: auto, max_len: int32) -> int32` | Reads up to `max_len` bytes into `buf`; returns bytes read |
| `write` | `write(fd: int32, buf: auto, len: int32) -> int32` | Writes `len` bytes |
| `close` | `close(fd: int32) -> int32` | Calls the native close helper and returns `0` |

Each function forwards to a `@c::fast_net_*` helper from `clib/net.c`. `write` accepts a `str` or a character array; `read` fills an allocated character array.

## Related

- [std::http](http.md) — request parsing, responses, and servers built on these sockets.
- [Backends & Known Limitations](../backends.md)

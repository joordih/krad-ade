# Workspace crates

The workspace keeps **one responsibility per crate**. See [the README](https://example.com/readme) or `crates/krad-rune/README.md`; ~~the old layout~~ is gone.

| Crate | Role | Files |
|:------|:-----|------:|
| `krad-extension-api` | Protocol between the app and **extension** programs | 42 |
| `krad-runtime` | Headless runtime that owns the live state | 318 |
| `krad-chat` | Live chats of each harness | 96 |

## How a turn runs

1. The runtime starts the harness
   - in the group's folder
   - with the tools of `krad_code`
2. Its text arrives in pieces
10. The view writes them out

- [x] Tables, lists and quotes
- [ ] Diagrams

> **Note:** a table still streaming waits for its divider.

```rust
fn backlog(shown: usize, end: usize) -> usize {
    // bytes left to write out
    end.saturating_sub(shown)
}
```

---

Done in *three* steps.

# jptr-resolver

A small JSON Pointer (RFC 6901) resolver I wrote while learning Rust. It reads a
JSON document from disk and prints whatever the pointer selects, which is handy
for pulling single fields out of webhook payloads.

## What it does

- Parses the document through a `BufReader`, so the file arrives in chunks instead of one big string.
- Walks the pointer one token at a time: object keys first, then array indexes.
- Turns `~1` back into `/` and `~0` back into `~` inside each token.
- An empty pointer returns the whole document.
- Prints strings in quotes unless you pass `--raw`.

## Usage

```sh
cargo run --quiet -- payload.json /items/0/name --raw
```

```
order.created
```

Without `--raw` the value comes back as compact JSON:

```sh
cargo run --quiet -- payload.json /meta/source
```

```
"webhook"
```

## Edge cases I ran into

- A pointer has to be empty or start with `/`; anything else is an error.
- `-` is a write placeholder in the spec, so reading it fails here.
- Numbers are kept as `f64`, which loses precision past 2^53.
- `\u` escapes are decoded one code unit at a time; surrogate pairs are not joined yet.

## Tests

```sh
cargo test
```

The tests feed documents from memory with `Cursor`, so there are no fixture files to keep in sync.

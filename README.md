# rgit

Minimalistic git-like content-addressed storage and object graph experiment, written in Rust.

## Features

- Clean, extensible object model (`Object` trait)
- Decoupled storage layer (`ObjectStore` trait)
- Stack-based traversal (`TreeWalker`)

## Usage

Why would you use this? Anyway, build and run with Cargo:

```bash
cargo build
# initialize CAS
cargo run -- --db rgit.db init
# populate with example data
cargo run -- --db rgit.db populate
# -> c32dea01411614c68fe8dde3d5d51b9c84c6642ecd467ab2bccf8adbca7f5443
cargo run -- --db rgit.db resolve c32d
# -> c32dea01411614c68fe8dde3d5d51b9c84c6642ecd467ab2bccf8adbca7f5443
cargo run -- --db rgit.db list c32dea01411614c68fe8dde3d5d51b9c84c6642ecd467ab2bccf8adbca7f5443
# ...
```

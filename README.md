<p align="center">
  <img src="Logo.svg" alt="C% Logo" width="160" />
</p>

# C% (C Percentage)

C% (`.cp`) is an object-oriented, statically typed programming language with built-in type limits, arrow data redirection (`->`), interpolated strings (`%"..."%`), `numerate` enums, and native C/C++ interoperability (`windows.h`, `xinput.h`, `@c { ... }`).

## Compilers

- **`rust_cpct/`** — Native C% compiler written in Rust (`cpct`), transpiling C% to C++17 and compiling with `g++`.
- **`cpct_self.cp`** — Self-hosted C% compiler written in C% itself.
- **`cpct.py`** — Python-based C% transpiler and CLI.

## Building & Running

### Build the Rust compiler

```bash
cd rust_cpct
cargo build --release
```

### Usage

```bash
cpct run file.cp [args...]
cpct build file.cp [-o out.exe]
cpct check file.cp
```

### Build the self-hosted compiler

```bash
cpct build cpct_self.cp -o cpct_self.exe
```

## Example (`game.cp`)

`game.cp` is a terminal arcade game (**Star Dodge**) written in C% using `std`, `windows.h`, and `xinput.h` (Xbox controller input + rumble + keyboard fallback).

```bash
cpct run game.cp
```

## Features

- **Type Limits:** `int(3, 100, 0)`, `float(5)`, `text(10)`, `int[4]`
- **Arrow Functions & Data Redirection:** `std.println -> [%"Hello ${name}"%].execute();`
- **Classes & Generics:** `class Sumar[int a, int b](text label)<Class T> { ... }`
- **Enums:** `numerate State { IDLE = 0, ACTIVE = 1 }`
- **Standard Library (`std`):** `println`, `print`, `readLine`, `random`, `math`, `text`, `file`, `system`, `toText`, `toInt`, `toFloat`, `sleep`, `exit`, `timeMs`
- **Native C/C++ Interop:** `#include<windows.h>`, `#include<xinput.h>`, `@c { ... }`, `c"..."`

## License

MIT License — see [LICENSE](LICENSE).

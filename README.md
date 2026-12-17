# birthdays

Shows upcoming and recent birthdays from `~/birthdays` in the terminal: the
three before today, today's, and the six after, with the age each person turns.

```
$ birthdays
1981-12-14 Jane Doe (45)
2026-12-17 *** TODAY ***
1990-12-17 John Doe (36)
----------
xxxx-01-01 Max Mustermann
```

Install with `cargo install birthdays`.

## File format

One entry per line: year, month, day and name, separated by whitespace. Use
placeholders such as `????`, `19xx` or `-` for an unknown year. Blank lines and
lines starting with `#` are ignored.

```
# year month day name
1981 12 14 Jane Doe
1990 12 17 John Doe
???? 01 01 Max Mustermann
```

The parser is also available as a library (`cargo add birthdays`); see
[the docs](https://docs.rs/birthdays) for `birthdays::read_birthdays()` and friends.

## License

MIT, see [LICENSE](LICENSE).

## History

This tool has been around since at least 2006 and was written in C#, C++,
Nemerle, Objective-C, OCaml, Ruby and Rust over the years. Those versions live on in
[polyglot-birthdays](https://github.com/roblillack/polyglot-birthdays); this
repository continues the Rust one.

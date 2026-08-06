# Changelog for `test-ws`

All notable changes to this project will be documented in this file.

The format is loosely based on
[Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

* Main repo is now on <https://codeberg.org/rkaj/test-ws>.
* Added some info to `README.md`.

## Version 0.4.0, 2026-08-06

* Support conjugation (cond-a && cond-b) in conditions.
  This is a breaking change, in that cond-a can no longer assume it goes
  to the end of the line, so they will use a shell-word instead.
  What used to be `contains one two` should now be written as
  `contains "one two"`, and `contains "hello"`, where the qoutes was
  litteral part ot the expected message, now needs to be written as
  `contains "\"hello\""`.
  For jsonpath, it should be no difference if the expected value was a
  json string, but arrays and objects now needs to be written without
  whitespace, so `[1, 2]` becomes `[1,2]`.

* Support other operators than `==` in conditions.
  Now, `==` and `!=` are supported for all values, and `>`, `>=`, `<`,
  and `<=` for strings and numbers.

## Version 0.3.0, 2026-08-04

* Support capturing variables and using them in later commands.
* Support line continuations.
* Added `--verbose` and `--quiet` flags (by using `log` rather than just
  `println` for messages).
* Don't do sync fs read from async context (read the test script before
  starting the async runtime instead).
* Updated dependencies.

## Version 0.2.0, 2026-07-31

* Support jsonpath conditions.
  When a received message parses as json, we can select parts of it with
  jsonquery, and see if the parts have the expected value.

* Handle timeouts.
  If an awaited message never arrives, the test needs to fail instead of
  just never completing.
  The default timeout is 10 seconds per "command" (non-comment line in the
  spec file) and applies to both `open`, `send` and `await` commands
  (checking conditions don't wait for anything, and timeout only happens at
  await points, so `check` commands can't time out).

* Did some refactoring, enabled some clippy lints.

## Version 0.1.0, 2026-07-29

Initial release.
Could open a websocket, send messages, await a message containing a specific
substring, and check that the message contained another substring.

# Test-ws

This is a command line testing tool for websocket servers.
It is inspired by [hurl](https://hurl.dev/), but instead of being built
around separate requests, a websocket is open until a new one is opened or
the test script ends and messages can be sent and received independently
of each other.

This project was started in 2026-07-29, there is not much documentation yet.
There is an annotated example in the [examples](examples) directory.

Releases are published on <https://crates.io>, so you can install the latest
release by running:

```sh
cargo install --locked test-ws
```

## Contributing

Contributions from humans, whether in the form of code or documentation in
pull requests, packaging for your favorite distribution, suggestions or
requests in issues or just a "thank you" in the mail, is very much welcome.
Please do not send me LLM output.

The main repo for issues and PRs are <https://codeberg.org/rkaj/test-ws>.
The author can also be reached by email at <rasmus@krats.se>
or at mastodon, [@rkaj@mastodon.nu](https://mastodon.nu/@rkaj).

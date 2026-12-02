# XA Wallet Generator

Generate Bitcoin, Solana, and Ethereum wallets locally in a native Windows desktop app. Use CPU workers or accelerate supported modes with an NVIDIA OpenCL GPU.

![XA Wallet Generator desktop interface](docs/native-generator.png)

## Run on Windows

Extract the ZIP, then open **Start XA Wallet Generator.cmd**. The first launch installs dependencies and builds the app. It requires Python (tested with 3.12), the Rust MSVC toolchain, Visual Studio C++ Build Tools, and Node.js with npm and `node:sqlite` support. Later launches use the bundled runtime.

The launcher console closes as soon as it starts the app. If setup, build, or launch fails, the console displays the exit code and crash log location. Press Enter to close it after an error, or use `--no-pause` for automation.

## Generate and save

Choose a network and select **Fast** for a fresh private key or **Recovery** for a new recovery phrase. Ethereum recovery uses CPU. Choose **Any wallet** to keep the first results, **Filtered hunt** to apply matching rules, or **Exact list** to enter targets or load a UTF-8 file with one target per line. Select **Start generating** to begin.

For Ethereum, choose a **Custom list** under **Exact word list** and paste as many targets as you need, separated by newlines, spaces, or commas. You can also use **Choose files** to add one or more UTF-8 files with one target per line. Each full `0x` address matches all 40 hex digits regardless of capitalization. Short entries without `0x` match exact-case text anywhere in the address. Any entry in the selected list can produce a match.

Open **Saved collection** to search, import, or export wallets. **Exports contain unencrypted private keys or recovery phrases.** Anyone with an export can spend funds from the wallets it contains.

## License

[AGPL-3.0-or-later](LICENSE) · [OpenCL notices](engine/gpu/THIRD_PARTY.md) · [Word-list licenses](docs/licenses/)

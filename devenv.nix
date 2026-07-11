{ ... }:

{
  # https://devenv.sh/languages/
  # Provides cargo, rustc, clippy, rustfmt and rust-analyzer.
  languages.rust.enable = true;

  # https://devenv.sh/tests/
  # Run with `devenv test`.
  enterTest = ''
    cargo test
  '';
}

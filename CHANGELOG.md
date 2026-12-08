# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0-beta.1] - 2026-12-08

### Added

- Generate directories and files from local templates with named variables, string defaults, and explicit input values
- Preview complete generation plans without creating output directories or files
- Render UTF-8 `.tmpl` files with single-pass substitution and literal placeholder escapes, preserve text line endings, and copy other resources byte for byte
- Reject existing files, structural conflicts, ASCII case aliases, overlapping template/output paths, and symbolic links before generation
- Offer `ask`, `keep`, and `clean` policies after write failures, including noninteractive retention and reports of partial writes and best-effort cleanup
- Provide shareable Ta module and feature templates with documented manual integration steps
- Provide native archives for Windows x86_64, Linux x86_64 (GNU/glibc), and macOS Apple Silicon and Intel, with bundled examples, documentation, dependency licenses, and SHA-256 checksums
- Document source installation, first use, and custom templates in an English README
- License Saien under Apache-2.0

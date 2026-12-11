# Contributing to All_In_One

Thank you for your interest in contributing to All_In_One!

## How to Contribute

### Reporting Issues

- Check if the issue already exists
- Include your Windows version and hardware info
- Provide steps to reproduce the problem
- Include error messages or screenshots if applicable

### Adding Installers

1. For files **under 100 MB**: 
   - Add them to the appropriate folder in `installers/`
   - Create a pull request

2. For files **over 100 MB**:
   - Attach them to a GitHub Release
   - Each release becomes a category in the app

### Code Contributions

1. Fork the repository
2. Create a new branch (`git checkout -b feature/your-feature`)
3. Make your changes
4. Test thoroughly on Windows 10 and 11 if possible
5. Commit with clear messages
6. Push to your fork
7. Create a pull request

### Code Style

- Follow Rust standard formatting (`cargo fmt`)
- Run `cargo clippy` and address warnings
- Add comments for complex logic
- Keep functions focused and testable

### Testing

Before submitting:
- Build with `cargo build --release`
- Test the executable on a clean Windows install if possible
- Verify installer detection works for your changes
- Check that the UI remains responsive

### Project Structure

- `src/main.rs` - UI and main application logic
- `src/config.rs` - Configuration management
- `src/github.rs` - GitHub API integration
- `src/drive.rs` - Google Drive integration
- `src/install.rs` - Installer detection and execution
- `src/hw.rs` - Hardware detection
- `src/ai.rs` - Smart Pick LLM integration

## License

By contributing, you agree that your contributions will be licensed under the MIT License.

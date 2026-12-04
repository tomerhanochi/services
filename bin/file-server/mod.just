# Build the file-server binary.
build:
    cargo build -p file-server

# Run the file-server tests.
test:
    cargo test -p file-server

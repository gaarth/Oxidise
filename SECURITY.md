# Security

Report a vulnerability through a private GitHub security advisory on this repository. Do not open a public issue for a security bug.

The devcontainer build uses the Docker socket on the host. That socket is root-equivalent on the machine that runs the daemon. Do not point it at an untrusted tree.

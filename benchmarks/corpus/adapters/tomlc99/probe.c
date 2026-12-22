#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include "toml.h"

int main(void) {
    char input[] = "[server]\nname = \"local\"\nport = 8080\n";
    char invalid[] = "[server";
    char error[100];
    toml_table_t *root = toml_parse(input, error, sizeof error);
    assert(root);
    toml_table_t *server = toml_table_in(root, "server");
    assert(server);
    toml_datum_t name = toml_string_in(server, "name");
    assert(name.ok && strcmp(name.u.s, "local") == 0);
    free(name.u.s);
    toml_datum_t port = toml_int_in(server, "port");
    assert(port.ok && port.u.i == 8080);
    toml_free(root);
    assert(toml_parse(invalid, error, sizeof error) == NULL);
    return 0;
}

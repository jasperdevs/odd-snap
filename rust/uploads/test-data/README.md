The tests of secure connections need a certificate for "localhost" that signed itself, and its key. They are made on
each PC and never committed. In this folder:

    MSYS_NO_PATHCONV=1 openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj /CN=localhost -addext subjectAltName=DNS:localhost -keyout localhost-key.pem -out localhost.pem

Without them those tests say "NOT TESTED" and pass, except in the builds on GitHub, where they fail.

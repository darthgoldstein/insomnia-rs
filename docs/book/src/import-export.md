# Import and export

**Import** (the dashboard's Import button, or the clipboard) reads:

- Insomnia export files (v4, and the older v1 to v3 formats), including environments and folders
- Postman collections (v2.1)
- Postman environment and globals files, which join the open collection as an environment (or become a
  collection of their own when none is open); disabled values are left out
- HAR files exported from a browser's network panel, or a single request or entry copied out of one
- OpenAPI and Swagger documents (JSON or YAML)
- a `curl` command, which becomes one request

Imports that fail say why. A file that is none of these formats is refused rather than guessed at.

**Export** writes the current collection as an Insomnia v4 export file, so it can be imported back, or into
Insomnia.

Pasted text over 512 KiB is imported as soon as it is pasted, without being shown in the dialog first.

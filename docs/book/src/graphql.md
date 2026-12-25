# GraphQL

A GraphQL body has a query editor and a variables editor. **Fetch Schema** sends the standard introspection query to
the request's URL, with its headers, auth and certificates. Once the schema is in, the query editor suggests the
fields of the selection the cursor is in, and a field's arguments inside its parentheses. The schema is kept until
the app quits; **Refresh Schema** fetches it again.

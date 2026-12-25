# Environments and templates

Values that change between setups, such as base URLs and tokens, belong in an environment. Put a variable in a URL,
header or body as `{{ name }}`; the app replaces it with the value from the active environment.

- Environments can be nested: a sub-environment inherits from its parent and overrides some of its values.
- A folder can have an environment of its own, which the requests inside it see.
- A private environment is marked as private (`isPrivate`) in an Insomnia export; it is still exported.
- A variable that has no value is shown in red in the URL bar, so a typo is visible.

Built-in template tags are written `{% name %}`: `uuid`, `now`, `timestamp` and `response`. Plugins can add more
(see [Plugins](plugins.md)).

Typing `{{` or `{%` in the URL bar, a header or query value, a form value or the body editor offers the variables
and tags that fit what you have typed: ↑ and ↓ choose, Enter or Tab accepts, Escape closes the list. In the URL bar,
variables and tags show as pills; clicking one shows its value and lets you swap or remove it.

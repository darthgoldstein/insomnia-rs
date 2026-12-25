# Scripts

A request can have a pre-request script, which runs before it is sent and can change it, and an after-response
script, which runs once the response is in and can check it. Scripts are JavaScript.

## The script object

Scripts get one object under three names: `insomnia` and `pm`, so that scripts written for Insomnia or Postman run
unchanged, and `api`, a neutral name for new scripts. The rest of this page writes `api`.

| Member                                                                           | What it is                                                                                                                                                         |
| -------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `api.environment`                                                                | The active environment's variables: `get(name)`, `set(name, value)`, `unset(name)`, `has(name)`, `toObject()` and `clear()`. A change is saved to the environment. |
| `api.variables`, `api.collectionVariables`, `api.globals`, `api.baseEnvironment` | The same variables as `api.environment`.                                                                                                                           |
| `api.request.url`, `api.request.method`                                          | The request's URL and method; a pre-request script can change them.                                                                                                |
| `api.request.headers`                                                            | `get(name)`, `has(name)`, `add({key, value})`, `upsert({key, value})`, `remove(name)`, `all()` and `toObject()`. Names match regardless of case.                   |
| `api.request.body.raw`                                                           | The request body as text; `api.request.body.text()` returns it too.                                                                                                |
| `api.response`                                                                   | In an after-response script only: `code`, `status`, `responseTime` (ms), `size` (bytes), `headers` (`get`, `has`, `all`, `toObject`), `text()` and `json()`.       |
| `api.test(name, fn)`                                                             | Runs `fn` and records a passed or failed test under `name`. Results show in the response pane.                                                                     |
| `api.expect(value)`                                                              | Chai-style checks, also available as plain `expect`.                                                                                                               |
| `api.info.eventName`                                                             | `"prerequest"` or `"afterResponse"`.                                                                                                                               |

`console.log`, `info`, `warn` and `error` write to the response pane's Console tab.

### Checks

`expect(value)` reads like a sentence. The connecting words `to`, `be`, `been`, `is`, `that`, `which`, `and`, `has`,
`have`, `with`, `at`, `of`, `same`, `does` and `deep` change nothing, and `not` turns a check around.

- Values: `.ok`, `.true`, `.false`, `.null`, `.undefined`, `.exist`, `.empty`
- Equality: `.equal(x)` (also `equals`, `eq`), `.eql(x)` for deep equality (also `eqls`)
- Numbers: `.above(n)` (`greaterThan`, `gt`), `.below(n)` (`lessThan`, `lt`), `.least(n)`, `.most(n)`
- Types: `.a(type)` or `.an(type)`, where type is `"string"`, `"number"`, `"object"`, `"array"`, `"null"` and so on
- Contents: `.include(x)` (`includes`, `contain`, `contains`), `.property(name[, value])`, `.lengthOf(n)`,
  `.match(regex)`, `.oneOf(list)`
- Responses: `expect(api.response).to.have.status(200)`

```js
api.test("the order was created", () => {
  expect(api.response.code).to.equal(201);
  const order = api.response.json();
  expect(order).to.have.property("id");
  api.environment.set("orderId", order.id);
});
```

## Limits

- A script has 10 seconds; one that runs longer is stopped with an error.
- When a pre-request script ends in an error, the request is not sent and the response pane shows the error.
  Environment changes the script made before the error are kept.
- Scripts run in a separate process with no file, network or process access: `require`, `fetch`,
  `XMLHttpRequest`, `setTimeout` and `process` are not there.
- Promises are not awaited, so `await` at the top level is an error.
- This is a subset of Insomnia's scripting API. A member that is not listed here is not there.

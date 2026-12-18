//! The example plugin written to the plugins folder on first run.

pub const EXAMPLE_NAME: &str = "example-plugin.js";
pub const EXAMPLE: &str = r#"// Example insomnia-rs plugin. Edit it, or add more *.js files next to it.
module.exports.requestHooks = [
  (context) => {
    context.request.setHeader('X-Plugin', 'example');
  },
];

module.exports.responseHooks = [
  (context) => {
    console.log('response status was', context.response.getStatusCode());
  },
];

module.exports.templateTags = [
  {
    name: 'shout',
    displayName: 'Shout',
    description: 'Upper-cases its argument',
    args: [{ displayName: 'Text', type: 'string' }],
    run(context, text) {
      return String(text).toUpperCase() + '!';
    },
  },
];
"#;

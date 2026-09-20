// Does the grammar actually colour anything?
//
// It is tempting to check a syntax file by reading it. This runs it instead, through the same
// TextMate engine VS Code uses, and asserts the scope of particular pieces of particular lines —
// including the two orderings that go wrong quietly: a `#` inside a string is not a comment, and a
// quote inside a comment does not start a string.

const fs = require('fs');
const path = require('path');
const vsctm = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');

const GRAMMAR = path.join(__dirname, '..', 'syntaxes', 'uredo.tmLanguage.json');
const WASM = path.join(__dirname, '..', 'node_modules', 'vscode-oniguruma', 'release', 'onig.wasm');

// (line, the text to find on it, the scope its first token must carry)
const SOURCE = [
  '##! A module doc.',
  '',
  '## An item doc.',
  '@derive(Debug)',
  'pub struct Contact:',
  '    name: String',
  '    email: String?',
  '',
  '    fn domain(self: take, tag: str) -> str?:',
  "        n = 42          # a note with a \" in it",
  '        print("hello, {name} # not a comment")',
  "        email.split('@').nth(1)",
  '',
  "fn longest<'a>(a: str) -> str:",
  '    a',
  'const MAX_LIMIT: usize = 200',
  'fn pick<T: Field>(x: T) -> T:',
];

const EXPECT = [
  [0, '##!', 'comment.line.documentation.module.uredo'],
  [2, '##', 'comment.line.documentation.uredo'],
  [3, '@derive', 'storage.modifier.attribute.uredo'],
  [4, 'struct', 'keyword.declaration.uredo'],
  [4, 'Contact', 'entity.name.type.uredo'],
  [5, 'String', 'support.type.primitive.uredo'],
  [6, '?', 'keyword.operator.optional.uredo'],
  [8, 'fn', 'keyword.declaration.uredo'],
  [8, 'domain', 'entity.name.function.uredo'],
  [8, 'take', 'keyword.other.passing-mode.uredo'],
  [8, '->', 'keyword.operator.uredo'],
  [9, '42', 'constant.numeric.uredo'],
  // a `"` inside a comment must not open a string
  [9, '#', 'comment.line.number-sign.uredo'],
  [9, '"', 'comment.line.number-sign.uredo'],
  [10, '"hello', 'string.quoted.double.uredo'],
  [10, '{name}', 'meta.interpolation.uredo'],
  // and a `#` inside a string must not open a comment
  [10, '#', 'string.quoted.double.uredo'],
  [11, "'@'", 'constant.character.uredo'],
  [13, "'a", 'storage.modifier.lifetime.uredo'],
  // a SCREAMING_CASE name is a constant and not a type
  [15, 'MAX_LIMIT', 'constant.other.uredo'],
  // but a one-letter type parameter is still a type
  [16, 'T', 'entity.name.type.uredo'],
];

async function main() {
  const registry = new vsctm.Registry({
    onigLib: oniguruma.loadWASM(fs.readFileSync(WASM).buffer).then(() => ({
      createOnigScanner: (p) => new oniguruma.OnigScanner(p),
      createOnigString: (s) => new oniguruma.OnigString(s),
    })),
    // `source.rust` is VS Code's own grammar and is not ours to load here; the `rust { … }` rule
    // still opens and closes, it simply has no inner grammar in this harness.
    loadGrammar: (scope) =>
      Promise.resolve(
        scope === 'source.uredo'
          ? vsctm.parseRawGrammar(fs.readFileSync(GRAMMAR).toString(), GRAMMAR)
          : null
      ),
  });

  const grammar = await registry.loadGrammar('source.uredo');
  const lines = SOURCE.map((line) => {
    const r = grammar.tokenizeLine(line, vsctm.INITIAL);
    return r.tokens.map((t) => ({ text: line.slice(t.startIndex, t.endIndex), scopes: t.scopes }));
  });

  let failures = 0;
  for (const [lineNo, needle, scope] of EXPECT) {
    const tokens = lines[lineNo];
    const at = SOURCE[lineNo].indexOf(needle);
    const token = tokens.find((t, i) => {
      const start = tokens.slice(0, i).reduce((n, x) => n + x.text.length, 0);
      return start <= at && at < start + t.text.length;
    });
    const got = token ? token.scopes : [];
    const ok = got.includes(scope);
    if (!ok) failures++;
    console.log(
      `  ${ok ? 'ok  ' : 'FAIL'}  line ${String(lineNo + 1).padStart(2)}  ${JSON.stringify(needle).padEnd(22)} ${
        ok ? scope : `expected ${scope}\n          got      ${got.join(' ')}`
      }`
    );
  }
  console.log(`\n${EXPECT.length - failures}/${EXPECT.length} scopes as expected`);
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});

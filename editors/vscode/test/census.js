// A census of what the grammar does to a real file: which scope each distinct word lands in.
// The assertions test what I thought of; this shows what I did not.
const fs = require('fs'), path = require('path');
const vsctm = require('vscode-textmate'), oniguruma = require('vscode-oniguruma');
const GRAMMAR = path.join(__dirname, '..', 'syntaxes', 'uredo.tmLanguage.json');
const WASM = path.join(__dirname, '..', 'node_modules', 'vscode-oniguruma', 'release', 'onig.wasm');
(async () => {
  const registry = new vsctm.Registry({
    onigLib: oniguruma.loadWASM(fs.readFileSync(WASM).buffer).then(() => ({
      createOnigScanner: (p) => new oniguruma.OnigScanner(p),
      createOnigString: (s) => new oniguruma.OnigString(s) })),
    loadGrammar: (s) => Promise.resolve(s === 'source.uredo'
      ? vsctm.parseRawGrammar(fs.readFileSync(GRAMMAR).toString(), GRAMMAR) : null) });
  const grammar = await registry.loadGrammar('source.uredo');
  const byScope = new Map();
  let stack = vsctm.INITIAL;
  for (const line of fs.readFileSync(process.argv[2], 'utf8').split('\n')) {
    const r = grammar.tokenizeLine(line, stack); stack = r.ruleStack;
    for (const t of r.tokens) {
      const text = line.slice(t.startIndex, t.endIndex).trim();
      if (!text) continue;
      const scope = t.scopes[t.scopes.length - 1].replace('.uredo', '');
      if (!byScope.has(scope)) byScope.set(scope, new Set());
      byScope.get(scope).add(text);
    }
  }
  for (const [scope, words] of [...byScope].sort()) {
    const list = [...words].filter(w => /^[\w'"@#]/.test(w)).slice(0, 12).join(' ');
    if (list) console.log(`  ${scope.padEnd(34)} ${list}`);
  }
})();

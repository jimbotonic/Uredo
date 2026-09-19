// The VS Code client for `uredo lsp`.
//
// It starts the compiler's own language server and gets out of the way. Everything the editor
// shows — diagnostics, hover, the outline, go to definition, completion, formatting — comes from
// the same front end `uredo check` uses, which is the property §28.2 asks for: an editor and a
// build that disagree about a file are two implementations, and Uredo has one.

const { workspace, window } = require('vscode');
const { LanguageClient, TransportKind } = require('vscode-languageclient/node');

let client;

function activate(context) {
  const settings = workspace.getConfiguration('uredo');
  const command = settings.get('server.path') || 'uredo';
  const server = { command, args: ['lsp'], transport: TransportKind.stdio };

  client = new LanguageClient(
    'uredo',
    'Uredo Language Server',
    { run: server, debug: server },
    {
      documentSelector: [{ scheme: 'file', language: 'uredo' }],
      // Jump-to-definition reads the sibling `.ure` files from disk, so the server should hear
      // about one changing outside the editor (§20.3 makes a file a module).
      synchronize: { fileEvents: workspace.createFileSystemWatcher('**/*.ure') },
      outputChannelName: 'Uredo',
    }
  );

  // A missing binary is the one failure every new user hits, and the protocol's own error for it
  // is "client uredo: couldn't create connection to server", which names nothing useful.
  client.start().catch(() => {
    window.showErrorMessage(
      `Uredo: could not run \`${command} lsp\`. Build the compiler (\`cd compiler && cargo build --release\`) ` +
        'and either put its `target/release` on your PATH or set `uredo.server.path` to the binary.'
    );
  });

  context.subscriptions.push({ dispose: () => client && client.stop() });
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };

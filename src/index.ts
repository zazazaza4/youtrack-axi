#!/usr/bin/env node
import { createRequire } from 'node:module';
import { program } from 'commander';
import { loadConfig } from './config.js';
import { sprintHome } from './commands/sprint.js';
import { runSetup } from './setup.js';
import { registerIssueCommands } from './commands/issues.js';
import { registerProjectCommands } from './commands/projects.js';
import { registerUserCommands } from './commands/users.js';

const require = createRequire(import.meta.url);
const pkg = require('../package.json') as { version: string };

program
  .name('youtrack-axi')
  .description('YouTrack CLI for AI agents — AXI compliant')
  .version(pkg.version);

program
  .option('--json', 'Output raw API JSON')
  .option('--raw', 'Output raw API JSON (alias for --json)')
  .action(async (opts: { json?: boolean; raw?: boolean }) => {
    const config = await loadConfig();
    await sprintHome(config, opts);
  });

program
  .command('setup')
  .description('Configure YouTrack credentials interactively')
  .action(runSetup);

const getConfig = () => loadConfig();
registerIssueCommands(program, getConfig);
registerProjectCommands(program, getConfig);
registerUserCommands(program, getConfig);

await program.parseAsync(process.argv);

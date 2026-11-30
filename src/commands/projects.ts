import type { Command } from 'commander';
import { ytGet, YtError } from '../client.js';
import { Toon, toonEmpty, toonError } from '../toon.js';
import type { Config } from '../config.js';
import { getFieldValue, isJsonOutput, issueId, printJson, type JsonOpts } from '../utils.js';

interface YtProject {
  id: string;
  name: string;
  shortName: string;
  description?: string;
  leader?: { login: string };
}

interface YtIssue {
  id: string;
  idReadable?: string;
  summary: string;
  customFields: Array<{ name: string; value: unknown }>;
}

interface YtCustomField {
  id: string;
  field: { name: string; fieldType: { valueType: string } };
  isPublic: boolean;
}

interface YtBundleValue {
  name: string;
  archived?: boolean;
}

export async function listProjects(config: Config, opts: JsonOpts = {}): Promise<void> {
  const projects = await ytGet<YtProject[]>(config, '/admin/projects', 'id,name,shortName', { '$top': '100' });

  if (isJsonOutput(opts)) {
    printJson(projects);
    return;
  }

  if (projects.length === 0) {
    toonEmpty('projects', '0 projects accessible');
    return;
  }

  new Toon()
    .array('projects', ['shortName', 'name'], projects.map(p => ({
      shortName: p.shortName,
      name: p.name,
    })))
    .help([
      'Run `youtrack-axi project get <shortName>` for project details',
      'Run `youtrack-axi project issues <shortName>` to list issues',
    ])
    .print();
}

export async function getProject(config: Config, id: string, opts: JsonOpts = {}): Promise<void> {
  const fields = 'id,name,shortName,description,leader(login)';
  let project: YtProject;
  try {
    project = await ytGet<YtProject>(config, `/admin/projects/${id}`, fields);
  } catch (e) {
    if (e instanceof YtError && e.statusCode === 404) {
      toonError(`project ${id} not found`);
    }
    throw e;
  }

  if (isJsonOutput(opts)) {
    printJson(project);
    return;
  }

  const t = new Toon()
    .scalar('id', project.shortName)
    .scalar('name', project.name)
    .scalar('leader', project.leader?.login ?? '');
  if (project.description) t.scalar('description', project.description);
  t.blank().help([
    `Run \`youtrack-axi project issues ${project.shortName}\` to list issues`,
    `Run \`youtrack-axi project fields ${project.shortName}\` to see custom fields`,
  ]);
  t.print();
}

export async function getProjectByName(config: Config, name: string, opts: JsonOpts = {}): Promise<void> {
  const projects = await ytGet<YtProject[]>(config, '/admin/projects', 'id,name,shortName', { '$top': '100' });
  const lower = name.toLowerCase();
  const match = projects.find(p =>
    p.name.toLowerCase() === lower || p.shortName.toLowerCase() === lower
  );
  if (!match) {
    toonError(`project "${name}" not found`, 'Run `youtrack-axi project list` to see all projects');
  }
  await getProject(config, match!.id, opts);
}

export async function getProjectIssues(config: Config, id: string, opts: JsonOpts = {}): Promise<void> {
  const issues = await ytGet<YtIssue[]>(config, '/issues', 'id,idReadable,summary,customFields(name,value(name))', {
    query: `project: ${id} #Unresolved`,
    '$top': '50',
  });

  if (isJsonOutput(opts)) {
    printJson(issues);
    return;
  }

  if (issues.length === 0) {
    toonEmpty('issues', `0 open issues in project ${id}`);
    return;
  }

  new Toon()
    .array('issues', ['id', 'summary', 'state'], issues.map(i => ({
      id: issueId(i),
      summary: i.summary,
      state: getFieldValue(i, 'State'),
    })))
    .help(['Run `youtrack-axi issue get <id>` for full details'])
    .print();
}

export async function getProjectFields(config: Config, id: string, opts: JsonOpts = {}): Promise<void> {
  const fields = await ytGet<YtCustomField[]>(
    config,
    `/admin/projects/${id}/customFields`,
    'id,field(name,fieldType(valueType)),isPublic',
    { '$top': '-1' }
  );

  if (isJsonOutput(opts)) {
    printJson(fields);
    return;
  }

  if (fields.length === 0) {
    toonEmpty('fields', `0 custom fields in project ${id}`);
    return;
  }

  new Toon()
    .array('fields', ['name', 'type', 'public'], fields.map(f => ({
      name: f.field.name,
      type: f.field.fieldType.valueType,
      public: String(f.isPublic),
    })))
    .help([`Run \`youtrack-axi project field-values ${id} <field>\` to see valid values`])
    .print();
}

export interface GetFieldValuesOpts extends JsonOpts {
  includeArchived?: boolean;
}

export async function getFieldValues(
  config: Config,
  projectId: string,
  fieldName: string,
  opts: GetFieldValuesOpts = {}
): Promise<void> {
  const fields = await ytGet<YtCustomField[]>(
    config,
    `/admin/projects/${projectId}/customFields`,
    'id,field(name)',
    { '$top': '-1' }
  );
  const match = fields.find(f => f.field.name.toLowerCase() === fieldName.toLowerCase());
  if (!match) {
    toonError(
      `field "${fieldName}" not found in project ${projectId}`,
      `Run \`youtrack-axi project fields ${projectId}\` to see available fields`
    );
  }

  const allValues = await ytGet<YtBundleValue[]>(
    config,
    `/admin/projects/${projectId}/customFields/${match!.id}/bundle/values`,
    'name,archived',
    { '$top': '-1' }
  );

  const values = opts.includeArchived ? allValues : allValues.filter(v => !v.archived);

  if (isJsonOutput(opts)) {
    printJson(values);
    return;
  }

  if (values.length === 0) {
    toonEmpty('values', `0 values for field "${fieldName}"`);
    return;
  }

  new Toon()
    .array('values', ['name'], values.map(v => ({ name: v.name })))
    .print();
}

export function registerProjectCommands(program: Command, getConfig: () => Promise<Config>): void {
  const project = program.command('project').description('Manage projects');

  project
    .command('list')
    .description('List all accessible projects')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .action(async (opts: JsonOpts) => { await listProjects(await getConfig(), opts); });

  project
    .command('get [id]')
    .description('Get project details by short name or display name')
    .option('--name <name>', 'Find by display name instead of short name')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi project get TW
  youtrack-axi project get --name "Teamwork"`)
    .action(async (id: string | undefined, opts: { name?: string; json?: boolean; raw?: boolean }) => {
      const config = await getConfig();
      if (opts.name) {
        await getProjectByName(config, opts.name, opts);
      } else if (id) {
        await getProject(config, id, opts);
      } else {
        toonError('provide a project short name or use --name', 'Run `youtrack-axi project list` to see all projects');
      }
    });

  project
    .command('issues <id>')
    .description('List open issues in a project')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .action(async (id: string, opts: JsonOpts) => { await getProjectIssues(await getConfig(), id, opts); });

  project
    .command('fields <id>')
    .description('List custom fields for a project')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .action(async (id: string, opts: JsonOpts) => { await getProjectFields(await getConfig(), id, opts); });

  project
    .command('field-values <id> <field>')
    .description('Get valid values for a custom field (excludes archived by default)')
    .option('--include-archived', 'Include archived values')
    .option('--json', 'Output raw API JSON')
    .option('--raw', 'Output raw API JSON (alias for --json)')
    .addHelpText('after', `
Examples:
  youtrack-axi project field-values TW State
  youtrack-axi project field-values TW Sprint
  youtrack-axi project field-values TW Sprint --include-archived`)
    .action(async (id: string, field: string, opts: GetFieldValuesOpts) => {
      await getFieldValues(await getConfig(), id, field, opts);
    });
}

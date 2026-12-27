#!/usr/bin/env node
// The one way to change a version and release. See docs/releasing.md.
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const USAGE = `Usage:
  node scripts/release.mjs app <patch|minor|major|X.Y.Z> [--dry-run] [--no-push]
  node scripts/release.mjs sdk <patch|minor|major|X.Y.Z> [--dry-run] [--no-push]
  node scripts/release.mjs check <tag>
  node scripts/release.mjs notes <version>`;

const BRANCH = 'main';
const REMOTE = 'origin';
const CHANGELOG = 'CHANGELOG.md';
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const TAG_PREFIX = { app: 'v', sdk: 'plugin-sdk-v' };

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const read = (file) => readFileSync(resolve(root, file), 'utf8');
const gitOk = (...args) => spawnSync('git', args, { cwd: root, stdio: 'ignore' }).status === 0;

class Refusal extends Error {}
const fail = (message) => {
  throw new Refusal(message);
};

const git = (...args) => {
  const { status, stdout, stderr, error } = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (status !== 0) fail(`git ${args[0]} failed:\n${error?.message ?? (stderr || stdout).trim()}`);
  return stdout.trim();
};

// Version fields. Each pattern captures what precedes the value, then the value, so that
// writing keeps the rest of the file (formatting, line endings) untouched.
const tomlVersion = (table) =>
  new RegExp(`(^\\[${table}\\]\\r?\\n(?:(?!\\[).*\\r?\\n)*?version = ")([^"]*)`, 'm');
const lockVersion = (name) =>
  new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${name}"\\r?\\nversion = ")([^"]*)`);
const packageName = (manifest) => read(manifest).match(/^name = "([^"]+)"/m)[1];

function versionFields(target) {
  if (target === 'sdk') {
    return [
      ['plugin-sdk/Cargo.toml', tomlVersion('package')],
      ['Cargo.lock', lockVersion(packageName('plugin-sdk/Cargo.toml'))],
    ];
  }
  const members = read('Cargo.toml').match(/^members = \[([^\]]*)\]/m)[1];
  const inheriting = [...members.matchAll(/"([^"]+)"/g)]
    .map(([, dir]) => `${dir}/Cargo.toml`)
    .filter((manifest) => /^version\.workspace = true/m.test(read(manifest)));
  return [
    ['package.json', /^( {2}"version": ")([^"]*)/m],
    ['package-lock.json', /^( {2}"version": ")([^"]*)/m],
    ['package-lock.json', /("": \{\s*"name": "[^"]*",\s*"version": ")([^"]*)/],
    ['Cargo.toml', tomlVersion('workspace\\.package')],
    ...inheriting.map((manifest) => ['Cargo.lock', lockVersion(packageName(manifest))]),
    ['backend/tauri.conf.json', /("package":\s*\{[^}]*?"version":\s*")([^"]*)/],
  ];
}

function versionIn(file, pattern, text = read(file)) {
  const match = text.match(pattern);
  if (!match) fail(`no version found in ${file} (${pattern})`);
  return match[2];
}

const parse = (version) => version.match(SEMVER)?.slice(1).map(Number) ?? fail(`not a version: ${version}`);
const compare = (a, b) => {
  const [x, y] = [parse(a), parse(b)];
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
};

function nextVersion(current, bump) {
  if (SEMVER.test(bump)) {
    if (compare(bump, current) < 0) fail(`${bump} is lower than the current version ${current}`);
    return bump;
  }
  const [major, minor, patch] = parse(current);
  if (bump === 'major') return `${major + 1}.0.0`;
  if (bump === 'minor') return `${major}.${minor + 1}.0`;
  if (bump === 'patch') return `${major}.${minor}.${patch + 1}`;
  return fail(`expected patch, minor, major or X.Y.Z, got "${bump}"`);
}

/** CHANGELOG as its preamble and `## ` sections, with LF line endings. */
function changelogSections(text) {
  const [preamble, ...sections] = text.replace(/\r\n/g, '\n').split(/^(?=## )/m);
  return {
    preamble,
    sections: sections.map((section) => {
      const end = section.indexOf('\n');
      const heading = section.slice(0, end);
      // The last section carries the link references; keep them apart from its body.
      const rest = section.slice(end + 1);
      const links = rest.search(/^\[[^\]]+\]: /m);
      return {
        heading,
        name: heading.match(/^## \[([^\]]+)\]/)?.[1],
        body: (links < 0 ? rest : rest.slice(0, links)).trim(),
        links: links < 0 ? '' : rest.slice(links),
      };
    }),
  };
}

/** Joins two section bodies, merging `### ` groups of the same name. */
function mergeBodies(into, from) {
  const groups = new Map();
  for (const body of [into, from]) {
    for (const chunk of body.split(/^(?=### )/m)) {
      const title = chunk.startsWith('### ') ? chunk.slice(0, chunk.indexOf('\n')).trim() : '';
      const content = chunk.slice(title.length).trim();
      if (content) groups.set(title, groups.has(title) ? `${groups.get(title)}\n${content}` : content);
    }
  }
  return [...groups].map(([title, content]) => (title ? `${title}\n${content}` : content)).join('\n\n');
}

/** Moves [Unreleased] into the section of `version`, creating it if needed. */
function releaseChangelog(text, version) {
  const { preamble, sections } = changelogSections(text);
  const unreleased = sections.find((section) => section.name === 'Unreleased');
  if (!unreleased) fail(`${CHANGELOG} has no [Unreleased] section`);
  const existing = sections.find((section) => section.name === version);
  if (existing && !unreleased.body) return text;
  if (existing) {
    existing.body = mergeBodies(existing.body, unreleased.body);
  } else {
    sections.splice(sections.indexOf(unreleased) + 1, 0, {
      heading: `## [${version}]`,
      name: version,
      body: unreleased.body,
      links: '',
    });
  }
  unreleased.body = '';
  const result =
    preamble +
    sections
      .map(({ heading, body, links }) => `${heading}\n${body ? `\n${body}\n` : ''}\n${links}`)
      .join('')
      .replace(/\n+$/, '\n');
  return text.includes('\r\n') ? result.replace(/\n/g, '\r\n') : result;
}

function notes(version) {
  const previous = git('tag', '--list', 'v*')
    .split(/\r?\n/)
    .map((tag) => tag.slice(1))
    .filter((tagged) => SEMVER.test(tagged) && compare(tagged, version) < 0)
    .sort(compare)
    .at(-1);
  const released = changelogSections(read(CHANGELOG)).sections.filter(
    ({ name }) =>
      SEMVER.test(name ?? '') && compare(name, version) <= 0 && (!previous || compare(name, previous) > 0),
  );
  if (!released.some(({ name }) => name === version)) fail(`${CHANGELOG} has no section for ${version}`);
  return released.map(({ heading, body }) => (body ? `${heading}\n\n${body}` : heading)).join('\n\n');
}

function check(tag) {
  const target = Object.keys(TAG_PREFIX).find((key) => tag.startsWith(TAG_PREFIX[key]));
  const version = target && tag.slice(TAG_PREFIX[target].length);
  if (!version || !SEMVER.test(version)) fail(`not a release tag: ${tag}`);
  const wrong = versionFields(target)
    .map(([file, pattern]) => [file, versionIn(file, pattern)])
    .filter(([, found]) => found !== version)
    .map(([file, found]) => `  ${file}: ${found}`);
  if (wrong.length) fail(`tag ${tag} does not match the version files:\n${wrong.join('\n')}`);
  console.log(`${tag} matches the version files`);
}

/** The app is built against plugin-sdk/, so that code must be what crates.io has. */
function requireReleasedSdk() {
  const version = versionIn('plugin-sdk/Cargo.toml', tomlVersion('package'));
  const tag = `${TAG_PREFIX.sdk}${version}`;
  if (!gitOk('rev-parse', '--verify', '--quiet', `refs/tags/${tag}`)) {
    fail(`SDK ${version} is not released (no tag ${tag}). Run first: node scripts/release.mjs sdk ${version}`);
  }
  if (!gitOk('diff', '--quiet', tag, 'HEAD', '--', 'plugin-sdk')) {
    fail(`plugin-sdk/ changed since ${tag}. Release the SDK first: node scripts/release.mjs sdk <patch|minor|major>`);
  }
}

/**
 * Refuses when the current version of the app or SDK was committed or tagged by a release
 * that never reached the remote: going on would skip it, or ship an app against it.
 */
function refuseUnpushedRelease(target, version, remoteRefs) {
  const head = remoteRefs.get(`refs/heads/${BRANCH}`);
  for (const key of Object.keys(TAG_PREFIX)) {
    const current = versionIn(...versionFields(key)[0]);
    const tag = `${TAG_PREFIX[key]}${current}`;
    if (remoteRefs.has(`refs/tags/${tag}`)) continue;
    const tagged = gitOk('rev-parse', '--verify', '--quiet', `refs/tags/${tag}`);
    const commit = git('log', '--format=%H %s', '--fixed-strings', `--grep=Release ${tag}`)
      .split('\n')
      .find((line) => line.slice(line.indexOf(' ') + 1) === `Release ${tag}`)
      ?.split(' ')[0];
    // Committed but not tagged: releasing that same version again is the retry.
    if (!tagged && (!commit || (key === target && current === version))) continue;

    const retry = tagged
      ? `git push --atomic ${REMOTE} ${BRANCH} refs/tags/${tag}`
      : `node scripts/release.mjs ${key} ${current}`;
    const undo = tagged ? [`git tag -d ${tag}`] : [];
    if (commit && !(head && gitOk('merge-base', '--is-ancestor', commit, head))) {
      undo.push(commit === git('rev-parse', 'HEAD') ? 'git reset --keep HEAD~1' : `git revert ${commit.slice(0, 10)}`);
    }
    fail(
      `${tag} was ${tagged ? 'tagged' : 'committed'} but its tag is not on ${REMOTE}.\n  retry: ${retry}` +
        (undo.length ? `\n  undo:  ${undo.join(' && ')}` : ''),
    );
  }
}

function release(target, bump, { dryRun, push }) {
  const fields = versionFields(target);
  const version = nextVersion(versionIn(...fields[0]), bump);
  const tag = `${TAG_PREFIX[target]}${version}`;
  const files = [...new Set(fields.map(([file]) => file))];
  if (target === 'app') files.push(CHANGELOG);

  const branch = git('rev-parse', '--abbrev-ref', 'HEAD');
  if (branch !== BRANCH) fail(`releases are made on ${BRANCH}, not ${branch}`);
  if (!gitOk('diff', '--cached', '--quiet')) fail('the index has staged changes; commit or unstage them');
  const dirty = git('status', '--porcelain', '--', ...files);
  if (dirty) fail(`files the release writes have uncommitted changes:\n${dirty}`);

  // Asked even with --no-push: only the remote tells whether a release really happened.
  const tags = Object.keys(TAG_PREFIX).map(
    (key) => `refs/tags/${TAG_PREFIX[key]}${versionIn(...versionFields(key)[0])}`,
  );
  const remoteRefs = new Map(
    git('ls-remote', REMOTE, `refs/heads/${BRANCH}`, `refs/tags/${tag}`, ...tags)
      .split('\n')
      .filter(Boolean)
      .map((line) => line.split('\t').reverse()),
  );
  refuseUnpushedRelease(target, version, remoteRefs);
  if (gitOk('rev-parse', '--verify', '--quiet', `refs/tags/${tag}`)) fail(`tag ${tag} already exists`);
  if (remoteRefs.has(`refs/tags/${tag}`)) fail(`tag ${tag} already exists on ${REMOTE}`);
  const head = remoteRefs.get(`refs/heads/${BRANCH}`);
  if (head && !gitOk('merge-base', '--is-ancestor', head, 'HEAD')) {
    fail(`${BRANCH} is behind ${REMOTE}/${BRANCH}; pull first`);
  }
  if (target === 'app') requireReleasedSdk();

  const contents = new Map(files.map((file) => [file, read(file)]));
  for (const [file, pattern] of fields) {
    const text = contents.get(file);
    versionIn(file, pattern, text);
    contents.set(file, text.replace(pattern, (_, prefix) => prefix + version));
  }
  if (target === 'app') contents.set(CHANGELOG, releaseChangelog(contents.get(CHANGELOG), version));
  const changed = files.filter((file) => contents.get(file) !== read(file));

  const pushArgs = ['push', '--atomic', REMOTE, BRANCH, `refs/tags/${tag}`];
  console.log(`Release ${tag}`);
  console.log(changed.length ? `  commit: ${changed.join(', ')}` : '  no file changes, no commit');
  console.log(`  tag:    ${tag}`);
  console.log(push ? `  push:   git ${pushArgs.join(' ')}` : '  push:   skipped (--no-push)');
  if (dryRun) {
    console.log('Dry run: nothing was changed.');
    return;
  }

  const rerun = `node scripts/release.mjs ${target} ${version}${push ? '' : ' --no-push'}`;
  if (changed.length) {
    for (const file of changed) writeFileSync(resolve(root, file), contents.get(file));
    try {
      git('add', '--', ...changed);
      git('commit', '-m', `Release ${tag}`);
    } catch (error) {
      fail(
        `${error.message}\nNothing was released; the version files are written.` +
          `\n  retry: fix the cause, then git add -- ${changed.join(' ')} && git commit -m "Release ${tag}" && ${rerun}` +
          `\n  undo:  git restore --staged --worktree --source=HEAD -- ${changed.join(' ')}`,
      );
    }
  }
  try {
    git('tag', '-a', tag, '-m', `Release ${tag}`);
  } catch (error) {
    const undo = changed.length ? '\n  undo:  git reset --keep HEAD~1' : '';
    fail(`${error.message}\nNothing was released.\n  retry: fix the cause, then ${rerun}${undo}`);
  }

  if (!push) {
    console.log(`Not pushed. To release: git ${pushArgs.join(' ')}`);
  } else if (spawnSync('git', pushArgs, { cwd: root, stdio: 'inherit' }).status !== 0) {
    const undo = changed.length ? `git tag -d ${tag} && git reset --keep HEAD~1` : `git tag -d ${tag}`;
    fail(`push failed; nothing was released.\n  retry: git ${pushArgs.join(' ')}\n  undo:  ${undo}`);
  }
}

/**
 * Without `--`, `npm run release app patch --dry-run` hands the script no option: npm keeps it
 * as its own config. Releasing anyway would do what the option was there to prevent.
 */
function refuseOptionsKeptByNpm() {
  const kept = ['dry_run', 'dryrun', 'push', 'no_push', 'nopush']
    .map((name) => `npm_config_${name}`)
    .filter((name) => process.env[name] !== undefined);
  if (kept.length) {
    fail(
      `npm kept an option for itself (${kept.join(', ')} is set), so nothing was done.` +
        '\n  run: node scripts/release.mjs <app|sdk> <bump> [--dry-run] [--no-push]',
    );
  }
}

try {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { 'dry-run': { type: 'boolean' }, 'no-push': { type: 'boolean' } },
  });
  const [command, argument, ...extra] = positionals;
  if (!argument || extra.length) fail(USAGE);
  if (command === 'app' || command === 'sdk') {
    refuseOptionsKeptByNpm();
    release(command, argument, { dryRun: values['dry-run'], push: !values['no-push'] });
  } else if (command === 'check') {
    check(argument);
  } else if (command === 'notes') {
    console.log(notes(argument));
  } else {
    fail(USAGE);
  }
} catch (error) {
  if (!(error instanceof Refusal) && !error.code?.startsWith('ERR_PARSE_ARGS')) throw error;
  console.error(`release: ${error.message}`);
  process.exit(1);
}

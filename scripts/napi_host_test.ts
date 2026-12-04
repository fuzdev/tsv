/**
 * The host triple from what a Node process reports: each platform package's own spelling.
 */

import { strictEqual } from 'node:assert';
import { test } from 'vitest';

import { SUPPORTED_TRIPLES } from './build_napi_packages.ts';
import { cdylib_filename, node_host_triple } from './napi_host.ts';

test("a Node host's triple is its platform package's name", () => {
	const hosts: Array<[Parameters<typeof node_host_triple>[0], string]> = [
		[{ platform: 'linux', arch: 'x64', glibc: true }, 'linux-x64-gnu'],
		[{ platform: 'linux', arch: 'arm64', glibc: true }, 'linux-arm64-gnu'],
		[{ platform: 'linux', arch: 'x64', glibc: false }, 'linux-x64-musl'],
		[{ platform: 'darwin', arch: 'arm64', glibc: false }, 'darwin-arm64'],
		[{ platform: 'darwin', arch: 'x64', glibc: false }, 'darwin-x64'],
		[{ platform: 'win32', arch: 'x64', glibc: false }, 'win32-x64']
	];
	for (const [node, triple] of hosts) strictEqual(node_host_triple(node), triple);
});

test('a Linux host without a glibc is musl', () => {
	strictEqual(
		node_host_triple({ platform: 'linux', arch: 'arm64', glibc: false }),
		'linux-arm64-musl'
	);
	strictEqual(node_host_triple({ platform: 'linux', arch: 'x64', glibc: true }), 'linux-x64-gnu');
});

test('only Linux reads the libc', () => {
	strictEqual(node_host_triple({ platform: 'win32', arch: 'x64', glibc: true }), 'win32-x64');
	strictEqual(node_host_triple({ platform: 'freebsd', arch: 'x64', glibc: false }), 'freebsd-x64');
});

test("cdylib_filename is cargo's cdylib name per platform", () => {
	strictEqual(cdylib_filename('tsv_napi', 'linux'), 'libtsv_napi.so');
	strictEqual(cdylib_filename('tsv_napi', 'darwin'), 'libtsv_napi.dylib');
	strictEqual(cdylib_filename('tsv_napi', 'win32'), 'tsv_napi.dll');
	strictEqual(cdylib_filename('tsv_ffi', 'linux'), 'libtsv_ffi.so');
	strictEqual(cdylib_filename('tsv_ffi', 'darwin'), 'libtsv_ffi.dylib');
	strictEqual(cdylib_filename('tsv_ffi', 'win32'), 'tsv_ffi.dll');
});

test("every supported triple's first segment is a platform cdylib_filename knows", () => {
	for (const triple of SUPPORTED_TRIPLES) {
		const platform = triple.slice(0, triple.indexOf('-'));
		strictEqual(['linux', 'darwin', 'win32'].includes(platform), true, triple);
	}
});

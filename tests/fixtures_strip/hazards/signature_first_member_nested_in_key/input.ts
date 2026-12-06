let a = 1;
class C {
	b = 1;
	x = class { m(): void; m() {} };
	'y' = class { [k: string]: unknown };
	#z = class { private [k]() {} };
	1 = class { private *g() {} };
	static w: T = class { n(): void; n() {} };
	v!: T = class { o(): void; o() {} };
	accessor u = class { p(): void; p() {} };
	c = 1;
	m({ [class { q(): void; q() {} }.k]: y }) {}
	d = 1;
	constructor({ [class { r(): void; r() {} }.k]: y }) {}
}

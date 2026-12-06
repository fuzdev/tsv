let a = 1;
class C {
	b = 1;
	x = class { ;          m() {} };
	'y' = class { ;                    };
	#z = class { ;       [k]() {} };
	1 = class { ;       *g() {} };
	static w    = class { ;          n() {} };
	v     = class { ;          o() {} };
	accessor u = class { ;          p() {} };
	c = 1;
	m({ [class { ;          q() {} }.k]: y }) {}
	d = 1;
	constructor({ [class {            r() {} }.k]: y }) {}
}

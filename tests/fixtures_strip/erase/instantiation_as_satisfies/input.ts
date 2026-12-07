f<T> as T;
f<T> satisfies T;
let a = f<T> as T;
let b = a.b<T, U> satisfies V;
let c = Type<number> as any;
fn(f<T> as T, g<U> satisfies U);

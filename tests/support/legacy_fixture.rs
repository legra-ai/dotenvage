//! A throwaway legacy X25519 identity and values encrypted to it with
//! `age` 1.3 (`age -e -i`), as produced by dotenvage releases before the
//! post-quantum cutover. Test data only: this key protects nothing.

/// Legacy X25519 identity.
pub const LEGACY_IDENTITY: &str =
    "AGE-SECRET-KEY-1D0HW8U35V30F5MCLFS5FU7YUT7UNX927V3TAF69RF3KZXZ643T5Q54H5ZF";

/// `legacy-alpha` encrypted to [`LEGACY_IDENTITY`].
pub const LEGACY_ALPHA: &str = "ENC[AGE:b64:YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBFcHI2c3NSdkIzTnBCdFp6STUreDdDMzF4L2tQaCttcTRSYm9sbmJFNmdVCmN5dGpsc09jczBsS2p2YlhZYkZhQWlyMXZVWlZtdXltencxZ3BjWUZmQWMKLS0tIDJvazRBL09hbDR2REYvMTN2MW9CN0t0Z3R0NWVzMllMMkttUjRoK0szTmcKnuY98UUZ491HsEXfFYLy2I8F+qla2tn0IKCgRDm526JkX9FeSP19MuVE0QA=]";

/// `legacy beta with spaces` encrypted to [`LEGACY_IDENTITY`].
pub const LEGACY_BETA: &str = "ENC[AGE:b64:YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBUU1JGNWQ0cmtLZHlFclgyS1VZNTJmT1RoTlg3ck16TktDZVA5Vm9jM1QwCmx0cDUxanc3Z0w4akoyTXdyUUMveDNrZFRMSTZ6TGxkRmt0d0FHODk4Z1UKLS0tIGI1blFXT3IyekZWeXNVbzBKaVN3aFhOdTVQZ2NINzU1S3Q2eE9uT3JWSE0Kg1917eX2Mt2QzSkiOY0ufDLhUvz2XnEg14B4+VGcpTNbLkpzf+HcrUi55rMXaWblDUn3kRHzKA==]";

/// `legacy-gamma` encrypted to [`LEGACY_IDENTITY`].
pub const LEGACY_GAMMA: &str = "ENC[AGE:b64:YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBkVW1OMXJCL05GR2YzNURyRVVQcmJsMWZkK2gyMmdLL09KcVM4cU5nQzI4Ci9nTy9ibUFwNitobjJLVjY4NHl6YlBkWmV2SFdza3lvWHlWdDFLZmtKWVkKLS0tIDFteWdGbjhzc29xWFdBb1V2eU1VVEU1VzV1bm94bkl3a2FsOExyakdCcU0KJwL4jWGU6sAPlNbXJRseyY+sTz8BxrljpdYrP0fq6w36KkwavVAVMt5AxOc=]";

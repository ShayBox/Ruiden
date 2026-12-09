//! Internal code-generation macros.

/// Declares a Modbus register map from one list of variants.
///
/// The `#[repr(u16)]` enum, `address()`, `name()`, the `ALL` table and the
/// `TryFrom<u16>` reverse lookup are all generated from the same list, so the
/// name table and the address lookup cannot drift apart from the enum.
macro_rules! register_map {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$field:meta])* $variant:ident = $addr:expr, )*
        }
    ) => {
        $(#[$meta])*
        #[allow(non_camel_case_types)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        $vis enum $name {
            $( $(#[$field])* $variant = $addr, )*
        }

        impl $name {
            /// Every register in the map, in address order.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// The register's Modbus address.
            #[must_use]
            pub const fn address(self) -> u16 {
                self as u16
            }

            /// The register's name, e.g. `"V_SET"`.
            #[must_use]
            #[allow(clippy::too_many_lines)]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)*
                }
            }
        }

        impl TryFrom<u16> for $name {
            type Error = u16;

            /// Converts a Modbus address into a known register.
            ///
            /// Returns the address back as the error when it is not a known register.
            #[allow(clippy::too_many_lines)]
            fn try_from(address: u16) -> Result<Self, Self::Error> {
                match address {
                    $($addr => Ok(Self::$variant),)*
                    _ => Err(address),
                }
            }
        }
    };
}

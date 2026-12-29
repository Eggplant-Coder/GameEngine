//! Playable identities have permanent wire IDs. A match holds one choice per
//! seat and can pick the same identity more than once. A stat row without a
//! registered identity is catalog data only.
use serde::{Deserialize, Serialize};

pub const TEAM_SIZE: usize = 5;
pub const SEATS: usize = 2 * TEAM_SIZE;
pub type Roster = [Champion; SEATS];

// Append only. build.rs verifies this order against protocol/schema.json.
// The current wire configuration dedicates one byte to each choice.
macro_rules! champions {
    ($($name:ident => $key:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Champion { $($name),+,
            // Single-skill fixtures use reserve stat rows without allocating wire IDs.
            #[cfg(test)]
            Amumu,
            #[cfg(test)]
            Veigar,
            #[cfg(test)] Malphite,
            #[cfg(test)] Soraka,
            #[cfg(test)] Kassadin,
            #[cfg(test)] Nasus,
            #[cfg(test)] Blitzcrank,
            #[cfg(test)] Gragas,
            #[cfg(test)] Tristana,
            #[cfg(test)] XinZhao,
            #[cfg(test)] Jax,
            #[cfg(test)] ChoGath,
        }

        impl Champion {
            pub const COUNT: usize = [$($key),+].len();
            pub const ALL: [Self; Self::COUNT] = [$(Self::$name),+];

            pub const fn key(self) -> &'static str {
                match self { $(Self::$name => $key),+, #[cfg(test)] Self::Amumu=>"amumu", #[cfg(test)] Self::Veigar=>"veigar",
                    #[cfg(test)] Self::Malphite=>"malphite",
                    #[cfg(test)] Self::Soraka=>"soraka",
                    #[cfg(test)] Self::Kassadin=>"kassadin",
                    #[cfg(test)] Self::Nasus=>"nasus",
                    #[cfg(test)] Self::Blitzcrank=>"blitzcrank",
                    #[cfg(test)] Self::Gragas=>"gragas",
                    #[cfg(test)] Self::Tristana=>"tristana",
                    #[cfg(test)] Self::XinZhao=>"xinzhao",
                    #[cfg(test)] Self::Jax=>"jax",
                    #[cfg(test)] Self::ChoGath=>"chogath",
                }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                match key { $($key => Some(Self::$name),)+ _ => None }
            }

            pub fn from_id(index: u8) -> Option<Self> {
                Self::ALL.get(usize::from(index)).copied()
            }
        }
    }
}

champions! {
    Ashe => "ashe",
    Garen => "garen",
    MasterYi => "masteryi",
    Ahri => "ahri",
    Leona => "leona",
    Ezreal => "ezreal",
    Darius => "darius",
    Vi => "vi",
    Lux => "lux",
    Morgana => "morgana",
}

/// Seat order on each side: bot, top, jungle, mid, support.
pub const DEFAULT_ROSTER: Roster = [
    Champion::Ashe,
    Champion::Garen,
    Champion::MasterYi,
    Champion::Ahri,
    Champion::Leona,
    Champion::Ezreal,
    Champion::Darius,
    Champion::Vi,
    Champion::Lux,
    Champion::Morgana,
];

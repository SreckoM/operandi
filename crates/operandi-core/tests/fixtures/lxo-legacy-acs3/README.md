# ACS3 legacy import excerpts

These excerpts are adapted from Auto Character System 3 by Lukasz Pazera,
revision 6805cdf6. Copyright (c) 2024 Lukasz Pazera.
MIT license. See [the license](../../../../../LICENSES/MIT-AutoCharacterSystem.txt).

- The proxy geometry and layer settings are one box from `Samples/Dog_Start.lxo`.
- The tag records come from the Bolo and Dog sample mesh items.
- The parent and modifier fixtures retain the proxy and use minimal links.
- The instance fixture uses the source-link layout in `Samples/Car_Start.lxo`.
- The inline fixture uses the character preset action layout from
  `Presets/Characters/Bolo.lxp` with a single position channel.
- The rig fixtures use the root and module tags from the Dog and Bolo
  character presets. The excerpted proxy links to Dog's left front leg.
  The binding fixture assigns the cage a single uniform map named for
  Bolo's saved chest influence.

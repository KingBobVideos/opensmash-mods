Super Mario adjustments — OpenSmash

plugin.nro: existing Cappy/possession adjustments (unchanged by the Elephant port).
elephant_forms.nro: Super Mario / Elephant native transformation bridge.

Down taunt switches Super Mario c40–c47 to Elephant Mario (Luigi c120).
Down taunt as Elephant switches back. Requires the enabled [Moveset] Elephant Mario folder.

The bridge is bundled here as a second code module so it can be enabled/disabled with
Super Mario's adjustments. Elephant models, animations and body/hurtboxes remain in
[Moveset] Elephant Mario. No new character-select tile is added.

Native switching derived from Everyone is AEGIS by X9!. The OpenSmash port preserves
the Lab bridge's executable code and changes one expected signature word to recognize
OpenSmash's pre-applied official Smashline patch. The other startup checks remain active.
.source contains the reproducible, original-hash-guarded binary port and its exact offsets.

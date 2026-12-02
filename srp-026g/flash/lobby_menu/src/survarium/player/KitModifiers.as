package survarium.player
{
   import survarium.constants.PlayerModifier;
   import survarium.data.SkillsTable;

   // The selected kit's own 68 player modifier floats, by index (survarium.constants.PlayerModifier):
   // what the exe sends with root.set_kit_modifiers before each weight callback
   // (client-patches/weight_ui_026g.c). srp puts the sums of the account's skills there; the kit's
   // items are not in them (the movie adds those itself).
   public final class KitModifiers
   {
      public static const COUNT:int = 68;

      private var _values:Array;

      // The medical skills' ranks a medicine card needs (docs/notes/medical-skills.md): from the
      // packed float 43 Potent Painkiller and Fast Bandaging; from float 45 Numb Legs, Take Cover (no
      // longer in the tree: TAKE_COVER), Unflinching, Concentration, Second Wind and Sharp Eye; each
      // at its bits of the skills table.
      private var _painkillerRank:int;

      private var _bandagingRank:int;

      private var _numbLegsRank:int;

      private var _takeCoverRank:int;

      private var _unflinchingRank:int;

      private var _concentrationRank:int;

      private var _sharpEyeRank:int;

      // Resistance's rank (skill 502), of the packed float 40 (docs/notes/artefact-skills.md, Transport).
      private var _resistanceRank:int;

      // The technical tree's digits in modifier 47, as technical_skills::FIELDS: [skill, ranks].
      private static const TECHNICAL:Array = packedIn(PlayerModifier.TECHNICAL_RANKS);

      // The technical skills' ranks by id; none when float 47 is no tree's.
      private var _technical:Object = {};

      public function KitModifiers(values:Array)
      {
         _values = values;
         parseTechnical(values[PlayerModifier.TECHNICAL_RANKS]);
         // As the exe's artefact Skills::parse: float 40 an exact integer below 2^15, Resistance at
         // most its ranks and Keeper's draw (srp's bits 9..11) at most 6, otherwise no artefact skill.
         var artefact:Object = packed(values[PlayerModifier.ARTEFACT_RANKS],15);
         if(artefact != null && valid(int(artefact),PlayerModifier.ARTEFACT_RANKS,[]) && (int(artefact) >> 9 & 7) <= 6)
         {
            _resistanceRank = rank(int(artefact),field(502,PlayerModifier.ARTEFACT_RANKS));
         }
         // As the exe's medical_skills: float 43 an exact integer below 2^24 and float 45 one below
         // 2^14, each rank field at most its skill's ranks, otherwise no medical skill at all.
         var medical:Object = packed(values[PlayerModifier.MEDICAL_RANKS],24);
         var comboField:Object = packed(values[PlayerModifier.COMBO_RANKS],14);
         if(medical == null || comboField == null) return;
         var bits:int = int(medical);
         var combo:int = int(comboField);
         if(!valid(bits,PlayerModifier.MEDICAL_RANKS,[]) || !valid(combo,PlayerModifier.COMBO_RANKS,[TAKE_COVER])) return;
         _painkillerRank = rank(bits,field(301,PlayerModifier.MEDICAL_RANKS));
         _bandagingRank = rank(bits,field(302,PlayerModifier.MEDICAL_RANKS));
         _numbLegsRank = rank(combo,field(303,PlayerModifier.COMBO_RANKS));
         _takeCoverRank = rank(combo,TAKE_COVER);
         _unflinchingRank = rank(combo,field(323,PlayerModifier.COMBO_RANKS));
         _concentrationRank = rank(combo,field(333,PlayerModifier.COMBO_RANKS));
         _sharpEyeRank = rank(combo,field(314,PlayerModifier.COMBO_RANKS));
      }

      // Take Cover's field in float 45, which the skills table no longer has (it left the tree): [first
      // bit, width, most ranks].
      private static const TAKE_COVER:Array = [2,2,2];

      // [first bit, width, most ranks] of `skill`'s field in the bit-field `modifier`, as the skills
      // table (crates/skills-table/skills.tsv) has it ("43:0..2", "40:8 43:20"); null if none.
      private static function field(skill:int, modifier:int) : Array
      {
         if(SkillsTable.packed[skill] == undefined) return null;
         for each(var place:String in String(SkillsTable.packed[skill]).split(" "))
         {
            var parts:Array = place.split(":");
            if(int(parts[0]) != modifier || parts.length != 2) continue;
            var range:Array = String(parts[1]).split("..");
            var first:int = int(range[0]);
            return [first,int(range[range.length - 1]) - first + 1,int(SkillsTable.ranks[skill])];
         }
         return null;
      }

      private static function rank(value:int, field:Array) : int
      {
         return value >> field[0] & (1 << field[1]) - 1;
      }

      // Whether every field of `modifier` (the table's skills there and `more`) is within its ranks.
      private static function valid(value:int, modifier:int, more:Array) : Boolean
      {
         var fields:Array = more.concat();
         for(var skill:String in SkillsTable.packed)
         {
            var at:Array = field(int(skill),modifier);
            if(at != null) fields.push(at);
         }
         for each(var f:Array in fields)
         {
            if(rank(value,f) > f[2]) return false;
         }
         return true;
      }

      // As technical_skills::Skills::parse: a whole number of -LOW..LOW, LOW the product of the digits'
      // radices but the last's; a negative one has the last (Bear Trap: its rank takes LOW away); the
      // rest is a mixed-radix number; Tank Pocket and Tank Depth never both.
      private function parseTechnical(value:Number) : void
      {
         var low:Number = 1;
         for(var i:int = 0; i < TECHNICAL.length - 1; i++) low *= TECHNICAL[i][1] + 1;
         if(!(value >= -low && value < low) || value != Math.floor(value)) return;
         var ranks:Object = {};
         ranks[TECHNICAL[TECHNICAL.length - 1][0]] = value < 0 ? 1 : 0;
         var rest:Number = value < 0 ? value + low : value;
         for(i = 0; i < TECHNICAL.length - 1; i++)
         {
            var radix:int = TECHNICAL[i][1] + 1;
            ranks[TECHNICAL[i][0]] = rest % radix;
            rest = Math.floor(rest / radix);
         }
         if(ranks[413] > 0 && ranks[414] > 0) return;
         _technical = ranks;
      }

      public function technicalRank(skill:int) : int
      {
         return int(_technical[skill]);
      }

      // What a technical skill gives at its rank in this kit.
      public function technicalValue(skill:int) : Number
      {
         return value(skill,technicalRank(skill));
      }

      // The skills table (crates/skills-table/skills.tsv, movie.json data): what `skill` gives at `rank`.
      public static function value(skill:int, rank:int) : Number
      {
         return Number(String(SkillsTable.values[skill]).split(",")[rank]);
      }

      // [skill, ranks] of the skills the table packs in `modifier`, in id order: a mixed-radix
      // modifier's digits.
      private static function packedIn(modifier:int) : Array
      {
         var out:Array = [];
         for(var skill:String in SkillsTable.packed)
         {
            if(int(SkillsTable.packed[skill]) == modifier) out.push([int(skill),int(SkillsTable.ranks[skill])]);
         }
         out.sort(function(a:Array, b:Array):int
         {
            return a[0] - b[0];
         });
         return out;
      }

      // A packed float: an exact integer of `width` bits, else null.
      private static function packed(value:Number, width:int) : Object
      {
         return value >= 0 && value < (1 << width) && value == Math.floor(value) ? int(value) : null;
      }

      // The floats as the exe gives them; null unless they are 68 finite numbers.
      public static function parse(values:Array) : KitModifiers
      {
         if(values == null || values.length != COUNT) return null;
         var parsed:Array = [];
         for each(var value:* in values)
         {
            if(!(value is Number) || !isFinite(value)) return null;
            parsed.push(Number(value));
         }
         return new KitModifiers(parsed);
      }

      public function at(index:int) : Number
      {
         return _values[index];
      }

      public function get painkillerRank() : int
      {
         return _painkillerRank;
      }

      public function get bandagingRank() : int
      {
         return _bandagingRank;
      }

      public function get numbLegsRank() : int
      {
         return _numbLegsRank;
      }

      public function get takeCoverRank() : int
      {
         return _takeCoverRank;
      }

      public function get unflinchingRank() : int
      {
         return _unflinchingRank;
      }

      public function get concentrationRank() : int
      {
         return _concentrationRank;
      }

      public function get sharpEyeRank() : int
      {
         return _sharpEyeRank;
      }

      public function get resistanceRank() : int
      {
         return _resistanceRank;
      }
   }
}

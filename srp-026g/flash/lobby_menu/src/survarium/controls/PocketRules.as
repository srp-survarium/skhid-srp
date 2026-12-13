package survarium.controls
{
   import survarium.constants.ItemCategory;
   import survarium.constants.QuickSlotSize;

   // A kit's pockets as its items take them (the server's KitLayout): each pocket's units and the
   // skills that change that. The player's own kit's: the exe's set_quick_slot_size and the
   // account's skills (PlayerInfo.pockets); another player's kit's: its value in the information
   // window (ofKit).
   public class PocketRules
   {

      private var _size:int;

      // Additional Medicine (322): a pocket holds one more medicine.
      private var _additionalMedicine:Boolean;

      // Toxic Smoke (441): a grenade of one unit takes one and a half of a pocket's units; Bear Trap
      // (444): a trap does (the server's KitLayout, PocketShare).
      private var _heavyGrenades:Boolean;

      private var _heavyTraps:Boolean;

      public function PocketRules(size:int, additionalMedicine:Boolean, heavyGrenades:Boolean, heavyTraps:Boolean)
      {
         super();
         this._size = Math.max(0,Math.min(PlayerInfo.MAX_POCKET_UNITS,size));
         this._additionalMedicine = additionalMedicine;
         this._heavyGrenades = heavyGrenades;
         this._heavyTraps = heavyTraps;
      }

      // The rules as a text: the same for the same pockets (a pocket's cell is drawn from them).
      public function get key() : String
      {
         return this._size + (this._additionalMedicine ? "m" : "") + (this._heavyGrenades ? "g" : "") + (this._heavyTraps ? "t" : "");
      }

      // A kit's value in the information window (exe patch 308, lobby_menu::fill_victory_screen_player):
      // `pocket_size` and the three skills, the kit's own as the game works them out for its own.
      public static function ofKit(kit:Object) : PocketRules
      {
         return new PocketRules(int(kit.pocket_size),kit.additional_medicine == true,kit.heavy_grenades == true,kit.heavy_traps == true);
      }

      // The most of an item of `category` and quick slot size `size` a pocket holds.
      public function units(category:uint, size:Number) : int
      {
         // Boosters share category 10 with drugs, but fill a whole pocket.
         if(size == QuickSlotSize.WHOLE)
            return 1;
         var total:int = this.total(category);
         // An item of more than one unit: as many as its units go into the pocket's, at least one
         // (the server's PocketShare: a pair half the pocket, one and a half two in three). In
         // halves, whole numbers: 2 x total / (2 x units).
         var halves:int = int(this.itemUnits(category,size) * 2);
         return Math.min(total,Math.max(1,int(2 * total / halves)));
      }

      // A pocket's units, whatever its items take.
      public function total(category:uint) : int
      {
         return Math.min(PlayerInfo.MAX_POCKET_UNITS,this._size + (this.medicineBonus(category) ? 1 : 0));
      }

      // Whether a pocket of `category` has Additional Medicine's extra unit.
      public function medicineBonus(category:uint) : Boolean
      {
         return this._additionalMedicine && category == ItemCategory.MEDKITS;
      }

      // The pocket units one item takes: 2 for the RGD-5 (its own, with or without Toxic Smoke),
      // 1.5 for another grenade with Toxic Smoke and a trap with Bear Trap; else 1.
      public function itemUnits(category:uint, size:Number) : Number
      {
         if(size == QuickSlotSize.PAIR) return 2;
         if((this._heavyGrenades && category == ItemCategory.GRENADES) || (this._heavyTraps && category == ItemCategory.BOOBY_TRAPS)) return 1.5;
         return 1;
      }
   }
}

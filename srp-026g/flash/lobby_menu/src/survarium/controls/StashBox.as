package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.rooms.Presses;
   import vs_fla.drop_11;

   // The box under the columns of a won mission's results: a round slot a stash of the mission. A found one
   // stands closed, a magnifier, until a press shows its item, which is in the inventory already; one not
   // found stands dim. The press is the movie's alone: nothing is asked or given by it.
   public class StashBox extends Sprite
   {
      // A mission has at most so many stashes: the box's room.
      public static const MOST:int = 3;
      private static const LIGHT:uint = 0xE8EEF2;
      private static const GREY:uint = 0xA9B6BF;
      private static const DIM:uint = 0x84939E;

      // The box's places, in the screen's units.
      private static const LEFT:Number = 30;
      private static const SLOTS:Number = 222;
      private static const APART:Number = 126;
      private static const TOP:Number = 568;
      // A slot's round: how far its middle is from where the slot is placed.
      private static const ROUND:Number = 37;
      private static const UNDER:Number = 75;
      private static const NAME_WIDE:Number = 120;
      private static const MISSING_ALPHA:Number = 0.35;

      private var _presses:Presses;
      private var _closed:int;
      private var _all:TextField;
      // Writes a text: (box, value, x, y, wide, size, colour, align, wrap).
      private var _write:Function;
      // Gives a slot the screen's hint of the item it shows.
      private var _hint:Function;

      // `items`: what the found stashes gave, in the order found; `total`: the mission's stashes.
      public function StashBox(items:Array, total:int, write:Function, hint:Function)
      {
         _presses = new Presses(this);
         _write = write;
         _hint = hint;
         _closed = items.length;
         _write(this,LocalizationData.getName("st_srp_results_stashes_box"),LEFT,582,150,15,GREY);
         _write(this,LocalizationData.format("st_srp_results_stashes_found",items.length,total),LEFT,600,150,22,LIGHT);
         _all = _write(this,LocalizationData.getName("st_srp_results_stash_all"),LEFT,628,150,13,GREY,"left",true);
         _all.visible = false;
         for(var i:int = 0; i < total; i++)
         {
            this.slot(SLOTS + i * APART,i < items.length ? items[i] : null);
         }
      }

      private function slot(x:Number, item:ItemData) : void
      {
         var slot:drop_11 = new drop_11();
         addChild(slot);
         var bounds:Rectangle = slot.getBounds(slot);
         slot.x = x - bounds.x - bounds.width / 2 + ROUND;
         slot.y = TOP - bounds.y;
         slot.mouseEnabled = slot.mouseChildren = false;
         _hint(slot as MovieClip);
         var under:TextField = _write(this,LocalizationData.getName(item != null ? "st_srp_results_stash_open" :
            "st_srp_results_stash_missing"),x + ROUND - NAME_WIDE / 2,TOP + UNDER,NAME_WIDE,14,
            item != null ? GREY : DIM,"center");
         if(item == null)
         {
            slot.alpha = MISSING_ALPHA;
            return;
         }
         var cover:Sprite = new Sprite();
         // nearly clear, not clear: the game gives no press to a fill of alpha 0
         cover.graphics.beginFill(0,0.01);
         cover.graphics.drawCircle(x + ROUND,TOP + ROUND,ROUND);
         cover.graphics.endFill();
         var sign:SearchIconButton = new SearchIconButton();
         var drawn:Rectangle = sign.getBounds(sign);
         sign.x = x + ROUND - drawn.x - drawn.width / 2;
         sign.y = TOP + ROUND - drawn.y - drawn.height / 2;
         cover.addChild(sign);
         addChild(cover);
         _presses.add(cover,function(pressed:DisplayObject) : void
         {
            if(cover.parent == null)
            {
               return;
            }
            removeChild(cover);
            slot.itemSlot.data = item;
            // a stack's count stands in its name under the slot: the renderer's own mark would cross it
            slot.itemSlot.textCount.alpha = 0;
            slot.mouseEnabled = slot.mouseChildren = true;
            under.textColor = LIGHT;
            under.text = named(item);
            _all.visible = --_closed == 0;
         });
      }

      // A stack with how many: "Silver  8 000".
      private static function named(item:ItemData) : String
      {
         if(!item.isStack || item.value <= 1)
         {
            return item.name;
         }
         var count:String = String(item.value);
         for(var at:int = count.length - 3; at > 0; at -= 3)
         {
            count = count.substr(0,at) + " " + count.substr(at);
         }
         return item.name + "  " + count;
      }
   }
}

package survarium.controls
{
   import survarium.data.IconContainer;
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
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
      private static const PICTURE_MARGIN:Number = 2;
      // A small picture is not blown up past the sheet's own pixels on a 1080p screen.
      private static const PICTURE_LARGEST:Number = 0.75;
      private static const UNDER:Number = 75;
      private static const NAME_WIDE:Number = 120;
      // A name too long for its slot goes down to letters of this size before its end is cut.
      private static const NAME_SMALLEST:Number = 11;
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
            // the slot's own picture is as wide as its square: the round has its own, over it
            slot.itemSlot.iconRenderer.visible = false;
            addChild(inRound(item.icon.bitmap.bitmapData,x + ROUND,TOP + ROUND));
            // a stack's count stands in its name under the slot: the renderer's own mark would cross it
            slot.itemSlot.textCount.alpha = 0;
            slot.mouseEnabled = slot.mouseChildren = true;
            under.textColor = LIGHT;
            fit(under,item.name,count(item));
            _all.visible = --_closed == 0;
         });
      }

      // An icon's picture in the middle of the round at `x`, `y`, so large that the corners of its box stay
      // PICTURE_MARGIN inside the round's edge: nothing of it can stick out. Where the picture lies in its cell
      // StashPictures knows, the game not giving its pixels back; a picture it does not know takes the whole
      // cell. Presses and the hint go through it to the slot.
      private static function inRound(cell:BitmapData, x:Number, y:Number) : Sprite
      {
         var found:Object = IconContainer.locate(cell);
         var box:Rectangle = found != null ? StashPictures.box(found.name,found.icon) : null;
         if(box == null)
         {
            box = cell.rect;
         }
         var picture:Bitmap = new Bitmap(cell,"auto",true);
         var diagonal:Number = Math.sqrt(box.width * box.width + box.height * box.height);
         picture.scaleX = picture.scaleY = Math.min(PICTURE_LARGEST,2 * (ROUND - PICTURE_MARGIN) / diagonal);
         picture.x = x - (box.x + box.width / 2) * picture.scaleX;
         picture.y = y - (box.y + box.height / 2) * picture.scaleY;
         var holder:Sprite = new Sprite();
         holder.name = "stashPicture";
         holder.mouseEnabled = holder.mouseChildren = false;
         holder.addChild(picture);
         return holder;
      }

      // How many a stack is of, as it stands after its name ("  8 000"); "" for another item.
      private static function count(item:ItemData) : String
      {
         if(!item.isStack || item.value <= 1)
         {
            return "";
         }
         var digits:String = String(item.value);
         for(var at:int = digits.length - 3; at > 0; at -= 3)
         {
            digits = digits.substr(0,at) + " " + digits.substr(at);
         }
         return "  " + digits;
      }

      // `name` and `after` on one line of the field: in smaller letters, then with the name's end cut away.
      private static function fit(field:TextField, name:String, after:String) : void
      {
         var format:TextFormat = field.defaultTextFormat;
         field.text = name + after;
         while(field.textWidth > NAME_WIDE - 4 && Number(format.size) > NAME_SMALLEST)
         {
            format.size = Number(format.size) - 1;
            field.defaultTextFormat = format;
            field.text = name + after;
         }
         for(var kept:int = name.length - 1; field.textWidth > NAME_WIDE - 4 && kept > 0; kept--)
         {
            field.text = name.substr(0,kept) + "\u2026" + after;
         }
      }
   }
}

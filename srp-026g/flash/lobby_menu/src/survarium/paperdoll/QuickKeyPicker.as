package survarium.paperdoll
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;

   // A quick place's key picker (docs/notes/quick-slots.md, "Any place on any key"): opened by a
   // click on the place's key badge, a row of the six quick keys under it, each the key's name,
   // the place's own lit. A click on one picks it (the place that had it takes this place's key);
   // a click anywhere else, or on the own key, closes it.
   //
   //    +------------------------------+
   //    | Quick key                    |
   //    | [3] [4] [5] [6] [7] [8]      |
   //    +------------------------------+
   public class QuickKeyPicker extends Sprite
   {
      private static const PAD:int = 4;

      private static const GAP:int = 3;

      private static const TEXT_SIZE:int = 13;

      private static const LIT:uint = 0x3A6EA5;

      private var _picked:Function;

      // `names` the six keys' texts, `own` the place's key (0..5), `picked(key)` on a pick.
      public function QuickKeyPicker(title:String, names:Array, own:int, picked:Function)
      {
         super();
         this._picked = picked;
         var head:TextField = text(title,0xA8B0B6);
         head.x = PAD;
         head.y = PAD - 2;
         addChild(head);
         var x:Number = PAD;
         var y:Number = head.y + Math.ceil(head.textHeight) + GAP;
         var h:Number = 0;
         for(var k:int = 0; k < names.length; k++)
         {
            var chip:Sprite = this.chip(String(names[k]),k == own);
            chip.x = x;
            chip.y = y;
            chip.name = "key" + k;
            addChild(chip);
            x += chip.width + GAP;
            h = Math.max(h,chip.height);
         }
         var w:Number = Math.max(x - GAP + PAD,head.x + head.width + PAD);
         graphics.beginFill(0x14181B,0.94);
         graphics.lineStyle(1,0x4A5359);
         graphics.drawRect(0,0,w,y + h + PAD);
         graphics.endFill();
         addEventListener(Event.ADDED_TO_STAGE,this.onAdded);
         addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
      }

      private static function text(value:String, color:uint) : TextField
      {
         var t:TextField = new TextField();
         t.defaultTextFormat = new TextFormat("Calibri",TEXT_SIZE,color,true);
         t.embedFonts = true;
         t.selectable = false;
         t.mouseEnabled = false;
         t.autoSize = TextFieldAutoSize.LEFT;
         t.text = value;
         return t;
      }

      private function chip(value:String, own:Boolean) : Sprite
      {
         var s:Sprite = new Sprite();
         var t:TextField = text(value,0xE6E6E6);
         t.x = PAD;
         s.addChild(t);
         var w:Number = Math.max(20,Math.ceil(t.textWidth) + 2 * PAD + 2);
         var h:Number = Math.ceil(t.textHeight) + 4;
         s.graphics.beginFill(own ? LIT : 0x000000,own ? 0.9 : 0.6);
         s.graphics.lineStyle(1,own ? 0x8FB7DB : 0x4A5359);
         s.graphics.drawRect(0,0,w,h);
         s.graphics.endFill();
         s.mouseChildren = false;
         s.buttonMode = true;
         s.addEventListener(MouseEvent.CLICK,this.onChip);
         return s;
      }

      // The key a click on chip `k` picks, as the harness asks it.
      public function pick(k:int) : void
      {
         var picked:Function = this._picked;
         this.close();
         if(picked != null)
         {
            picked(k);
         }
      }

      public function close() : void
      {
         this._picked = null;
         if(parent != null)
         {
            parent.removeChild(this);
         }
      }

      private function onChip(e:MouseEvent) : void
      {
         e.stopPropagation();
         this.pick(int(String((e.currentTarget as DisplayObject).name).substr(3)));
      }

      private function onAdded(e:Event) : void
      {
         stage.addEventListener(MouseEvent.MOUSE_DOWN,this.onStageDown,true);
      }

      private function onRemoved(e:Event) : void
      {
         if(stage != null)
         {
            stage.removeEventListener(MouseEvent.MOUSE_DOWN,this.onStageDown,true);
         }
      }

      // A press outside the picker closes it.
      private function onStageDown(e:MouseEvent) : void
      {
         var at:DisplayObject = e.target as DisplayObject;
         while(at != null)
         {
            if(at == this)
            {
               return;
            }
            at = at.parent;
         }
         this.close();
      }
   }
}

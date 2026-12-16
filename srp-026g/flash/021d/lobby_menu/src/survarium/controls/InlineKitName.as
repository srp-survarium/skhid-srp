package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.geom.Point;
   import flash.text.TextField;
   import flash.text.TextFieldType;
   import flash.text.TextFormat;
   import flash.ui.Keyboard;

   // A tab can replace its caption on rollover. Keep the input beside it,
   // with the same lifetime and Esc handling as the other transient controls.
   public class InlineKitName extends Sprite
   {
      protected var input:TextField = new TextField();
      protected var original:String;
      private var allowEmpty:Boolean;
      private var accept:Function;

      public function InlineKitName(host:DisplayObjectContainer, row:DisplayObject, span:int,
                                    initial:String, allowEmpty:Boolean, accept:Function, limit:int = 16)
      {
         super();
         name = "kitRename";
         original = initial;
         this.allowEmpty = allowEmpty;
         this.accept = accept;
         var at:Point = host.globalToLocal(row.localToGlobal(new Point(2,2)));
         x = Math.round(at.x);
         y = Math.round(at.y);
         input.defaultTextFormat = new TextFormat("Calibri",16,0xffe6ca,true,null,null,null,null,"center");
         input.type = TextFieldType.INPUT;
         input.embedFonts = true;
         input.maxChars = limit;
         input.width = span;
         input.height = 25;
         input.y = 3;
         input.text = initial;
         addChild(input);
         input.addEventListener(Event.CHANGE,draw);
         input.addEventListener(KeyboardEvent.KEY_DOWN,key);
         input.addEventListener(KeyboardEvent.KEY_UP,key);
         draw();
         host.addChild(this);
         Transient.open(this,row,cancel);
         stage.focus = input;
         input.setSelection(0,input.length);
      }

      protected function valid() : Boolean
      {
         return (allowEmpty && input.length == 0) || (input.length >= 3 && input.length <= input.maxChars);
      }

      private function draw(e:Event = null) : void
      {
         graphics.clear();
         graphics.lineStyle(1,valid() ? 0xb6824c : 0xb3452b);
         graphics.beginFill(0x151211);
         graphics.drawRect(0,0,input.width,30);
         graphics.endFill();
      }

      private function key(e:KeyboardEvent) : void
      {
         if(e.keyCode != Keyboard.ENTER) return;
         e.stopImmediatePropagation();
         if(e.type != KeyboardEvent.KEY_UP) return;
         if(input.text == original) cancel();
         else if(valid()) submit();
      }

      protected function submit() : void
      {
         var text:String = input.text;
         cancel();
         accept(text);
      }

      protected function cancel() : void
      {
         Transient.closed(this);
         if(stage && stage.focus == input) stage.focus = null;
         if(parent) parent.removeChild(this);
      }
   }
}

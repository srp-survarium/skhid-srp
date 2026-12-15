package survarium.upgrade
{
   import flash.display.DisplayObjectContainer;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Modals;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.player.LocalPlayerProfile;

   // One inventory item for the lifetime of the dialog, even if a refresh selects another tile.
   // The inventory reuses its ItemData until that instance is removed or changes kind.
   public class ReticlePanel extends Sprite
   {
      private static const WIDTH:int = 842;
      private static const HEIGHT:int = 342;
      private static const ARROW:int = 40;
      private static const KEYS:Array = ["PgUp / PgDn","End","Home","Ins / Del"];

      public var dialog:Sprite = new Sprite();
      public var title:TextField;
      public var itemName:TextField;
      public var closeButton:CloseButtonDef = new CloseButtonDef();
      public var preview:ReticlePreview = new ReticlePreview();
      public var labels:Array = [];
      public var values:Array = [];
      public var backArrows:Array = [];
      public var nextArrows:Array = [];
      private var _current:ItemData;

      public function ReticlePanel()
      {
         super();
         name = "reticleEditor";
         addChild(dialog);
         plate(0,0,WIDTH,HEIGHT,0x03070A);
         plate(2,2,WIDTH - 4,HEIGHT - 4,0x415159);
         plate(3,3,WIDTH - 6,HEIGHT - 6,0x10191F);
         plate(3,3,WIDTH - 6,60,0x090F14);
         plate(3,63,WIDTH - 6,1,0x344047);
         plate(3,63,258,2,0xD6A35D);
         title = SightButton.field(dialog,"reticleTitle",24,15,222);
         itemName = SightButton.field(dialog,"itemName",252,14,522);
         closeButton.setActualSize(36,36);
         closeButton.x = WIDTH - 50;
         closeButton.y = 14;
         closeButton.addEventListener(ButtonEvent.CLICK,close);
         dialog.addChild(closeButton);
         preview.x = 132;
         preview.y = 202;
         preview.scaleX = preview.scaleY = 1.86;
         dialog.addChild(preview);
         plate(261,86,1,232,0x344047);
         for each(var stepper:int in ReticleChoice.STEPPERS)
         {
            var top:int = 86 + stepper * 62;
            labels[stepper] = SightButton.field(dialog,"reticleLabel" + stepper,286,top + 7,150);
            plate(448,top,244,46,0x070D11);
            backArrows[stepper] = addArrow("reticleBack" + stepper,448,top,false);
            values[stepper] = SightButton.field(dialog,"reticleValue" + stepper,448 + ARROW,top + 5,244 - 2 * ARROW);
            nextArrows[stepper] = addArrow("reticleNext" + stepper,692 - ARROW,top,true);
            SightButton.fit(SightButton.field(dialog,"key" + stepper,700,top + 9,128),KEYS[stepper],0x91A4B0,18);
         }
         addEventListener(MouseEvent.CLICK,onClick);
      }

      public function get current() : ItemData
      {
         return _current;
      }

      public function open(host:DisplayObjectContainer, item:ItemData) : void
      {
         _current = item;
         host.addChild(this);
         stage.addEventListener(Event.RESIZE,layout,false,-1);
         stage.focus = this;
         layout();
         refresh();
         Modals.open(this,Modals.LOBBY,close,shown);
      }

      private function shown() : Boolean
      {
         return stage != null && visible;
      }

      private function layout(event:Event = null) : void
      {
         var w:Number = MainScene.stageWidth;
         var h:Number = MainScene.stageHeight;
         graphics.clear();
         graphics.beginFill(0x020508,0.68);
         graphics.drawRect(0,0,w,h);
         graphics.endFill();
         dialog.scaleX = dialog.scaleY = Math.min(1,(w - 32) / WIDTH,(h - 32) / HEIGHT);
         dialog.x = Math.round((w - WIDTH * dialog.scaleX) / 2);
         dialog.y = Math.round((h - HEIGHT * dialog.scaleY) / 2);
      }

      private function onClick(event:MouseEvent) : void
      {
         if(event.target == this)
         {
            close();
         }
      }

      public function close(event:Event = null) : void
      {
         Modals.leave(this);
         if(stage)
         {
            stage.removeEventListener(Event.RESIZE,layout);
            if(stage.focus && contains(stage.focus))
            {
               stage.focus = null;
            }
         }
         if(parent)
         {
            parent.removeChild(this);
         }
         _current = null;
      }

      // Each step is saved immediately. Only the account's reply changes the preview.
      public function refresh() : void
      {
         var choice:ReticleChoice = _current.reticle;
         SightButton.fit(title,LocalizationData.getName("st_srp_reticle_title"),0xCED9DE,23,"left");
         SightButton.fit(itemName,_current.name,0xF5D6A0,25,"left");
         preview.show(choice);
         for each(var stepper:int in ReticleChoice.STEPPERS)
         {
            SightButton.fit(labels[stepper],LocalizationData.getName(ReticleChoice.labelKey(stepper)),0xB4C0C7,22,"left");
            SightButton.fit(values[stepper],choice.text(stepper),0xEFF3F2,24);
            PageArrow(backArrows[stepper]).enabled = choice.canStep(stepper,-1);
            PageArrow(nextArrows[stepper]).enabled = choice.canStep(stepper,1);
         }
      }

      private function plate(x:int, y:int, w:int, h:int, colour:uint) : void
      {
         dialog.graphics.beginFill(colour);
         dialog.graphics.drawRect(x,y,w,h);
         dialog.graphics.endFill();
      }

      private function addArrow(id:String, left:int, top:int, right:Boolean) : PageArrow
      {
         var arrow:PageArrow = new PageArrow();
         arrow.name = id;
         arrow.pointRight = right;
         arrow.resizeArrow(ARROW,46);
         arrow.x = left;
         arrow.y = top;
         arrow.addEventListener(ButtonEvent.CLICK,onArrow);
         dialog.addChild(arrow);
         return arrow;
      }

      private function onArrow(event:ButtonEvent) : void
      {
         var arrow:PageArrow = event.currentTarget as PageArrow;
         var stepper:int = nextArrows.indexOf(arrow);
         var direction:int = 1;
         if(stepper < 0)
         {
            stepper = backArrows.indexOf(arrow);
            direction = -1;
         }
         if(stepper < 0 || !_current || !arrow.enabled || !_current.reticle.canStep(stepper,direction))
         {
            return;
         }
         var choice:ReticleChoice = _current.reticle.stepped(stepper,direction);
         LocalPlayerProfile.itemCall("srp_set_reticle",_current.itemId,choice.value(ReticleChoice.PATTERN),choice.value(ReticleChoice.SIZE),choice.value(ReticleChoice.COLOUR),choice.value(ReticleChoice.BRIGHTNESS));
      }
   }
}

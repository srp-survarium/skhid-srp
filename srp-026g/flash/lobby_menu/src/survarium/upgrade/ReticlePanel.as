package survarium.upgrade
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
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
      private static const WIDTH:int = 598;
      private static const HEIGHT:int = 436;
      private static const ARROW:int = 40;
      private static const KEYS:Array = ["PgUp / PgDn","End","Home","Ins / Del"];

      public var dialog:Sprite = new Sprite();
      public var title:TextField;
      public var itemName:TextField;
      public var closeButton:CloseButtonDef = new CloseButtonDef();
      public var preview:ReticlePreview = new ReticlePreview();
      public var hint:TextField;
      private var obscured:Array = [];
      private var dragFrom:Point;
      private var turn:int;
      private var tilt:int;
      private var zoom:int;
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
         plate(3,3,WIDTH - 6,103,0x090F14);
         plate(3,106,WIDTH - 6,1,0xD6A35D);
         title = SightButton.field(dialog,"reticleTitle",112,16,382);
         itemName = SightButton.field(dialog,"itemName",112,52,458);
         closeButton.setActualSize(36,36);
         closeButton.x = WIDTH - 50;
         closeButton.y = 14;
         closeButton.addEventListener(ButtonEvent.CLICK,close);
         dialog.addChild(closeButton);
         preview.x = 55;
         preview.y = 54;
         preview.scaleX = preview.scaleY = 0.66;
         dialog.addChild(preview);
         plate(3,372,WIDTH - 6,61,0x090F14);
         hint = SightButton.field(dialog,"previewHint",14,390,WIDTH - 28);
         for each(var stepper:int in ReticleChoice.STEPPERS)
         {
            var top:int = 125 + stepper * 62;
            labels[stepper] = SightButton.field(dialog,"reticleLabel" + stepper,23,top + 7,150);
            plate(185,top,244,46,0x070D11);
            backArrows[stepper] = addArrow("reticleBack" + stepper,185,top,false);
            values[stepper] = SightButton.field(dialog,"reticleValue" + stepper,185 + ARROW,top + 5,244 - 2 * ARROW);
            nextArrows[stepper] = addArrow("reticleNext" + stepper,429 - ARROW,top,true);
            SightButton.fit(SightButton.field(dialog,"key" + stepper,437,top + 9,141),KEYS[stepper],0x91A4B0,18);
         }
         doubleClickEnabled = true;
         addEventListener(MouseEvent.MOUSE_DOWN,onDown);
         addEventListener(MouseEvent.MOUSE_WHEEL,onWheel);
         addEventListener(MouseEvent.DOUBLE_CLICK,onReset);
      }

      public function get current() : ItemData
      {
         return _current;
      }

      public function open(host:DisplayObjectContainer, item:ItemData) : void
      {
         _current = item;
         // Keep inventory objects and the attachment window alive for account updates.
         // Only their drawing is obscured while the workbench fills the view.
         for each(var key:String in ["inventory_list","player_profile","item_control","modifierWindow"])
         {
            if(key in host)
            {
               var layer:DisplayObject = host[key] as DisplayObject;
               if(layer)
               {
                  obscure(layer);
                  // The attachment hint is reparented to the lobby by UpgradeWindow.
                  if(layer is UpgradeWindow) obscure(UpgradeWindow(layer).infoContainer);
               }
            }
         }
         host.addChild(this);
         resetView();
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
         graphics.beginFill(0x020508,0.01);
         graphics.drawRect(0,0,w,h);
         graphics.endFill();
         dialog.scaleX = dialog.scaleY = Math.min(1,w * 0.34 / WIDTH,(h - 32) / HEIGHT);
         dialog.x = Math.round(w - WIDTH * dialog.scaleX - Math.min(w * 0.048,112));
         dialog.y = Math.round((h - HEIGHT * dialog.scaleY) / 2);
      }

      private function obscure(layer:DisplayObject) : void
      {
         if(layer)
         {
            obscured.push({layer:layer,alpha:layer.alpha});
            layer.alpha = 0;
         }
      }

      private function inspect() : void
      {
         if(_current)
         {
            ExternalInterface.call("srp_inspect_reticle",_current.itemId,turn,tilt,zoom);
         }
      }

      private function resetView() : void
      {
         turn = 0;
         tilt = 800;
         zoom = 100;
         inspect();
      }

      private function onReset(event:MouseEvent) : void
      {
         if(event.target == this) resetView();
      }

      private function onWheel(event:MouseEvent) : void
      {
         if(event.target != this || !event.delta) return;
         zoom = Math.max(50,Math.min(160,zoom + (event.delta > 0 ? 10 : -10)));
         inspect();
         event.stopPropagation();
      }

      private function onDown(event:MouseEvent) : void
      {
         if(event.target != this) return;
         dragFrom = new Point(event.stageX,event.stageY);
         stage.addEventListener(MouseEvent.MOUSE_MOVE,onMove);
         stage.addEventListener(MouseEvent.MOUSE_UP,stopDragView);
         stage.addEventListener(Event.MOUSE_LEAVE,stopDragView);
      }

      private function onMove(event:MouseEvent) : void
      {
         var rate:Number = 3600 / stage.stageHeight;
         turn = (turn + Math.round((event.stageX - dragFrom.x) * rate) % 3600 + 3600) % 3600;
         tilt = Math.max(0,Math.min(1600,tilt + Math.round((event.stageY - dragFrom.y) * rate)));
         dragFrom = new Point(event.stageX,event.stageY);
         inspect();
      }

      private function stopDragView(event:Event = null) : void
      {
         if(stage)
         {
            stage.removeEventListener(MouseEvent.MOUSE_MOVE,onMove);
            stage.removeEventListener(MouseEvent.MOUSE_UP,stopDragView);
            stage.removeEventListener(Event.MOUSE_LEAVE,stopDragView);
         }
         dragFrom = null;
      }

      public function close(event:Event = null) : void
      {
         if(!_current) return;
         stopDragView();
         ExternalInterface.call("srp_end_inspection");
         for each(var entry:Object in obscured)
         {
            entry.layer.alpha = entry.alpha;
         }
         obscured.length = 0;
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

      // The game previews a step at once. The server confirms the values below.
      public function refresh() : void
      {
         var choice:ReticleChoice = _current.reticle;
         SightButton.fit(title,LocalizationData.getName("st_srp_reticle_title"),0xCED9DE,23,"left");
         SightButton.fit(itemName,_current.name,0xF5D6A0,25,"left");
         SightButton.fit(hint,LocalizationData.getName("st_srp_reticle_preview_hint"),0xB4C0C7,19);
         preview.show(choice,true);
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

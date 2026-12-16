package
{
   import flash.display.DisplayObject;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.controls.ButtonBarDynam;
   import survarium.controls.ItemInfoRenderer;
   import survarium.data.ItemData;
   import survarium.item.ArmourSet;
   import survarium.player.ArmourSummary;
   import survarium.player.ArmourProgress;
   import survarium.player.LocalPlayerProfile;

   public dynamic class InventoryItemHint extends ItemInfoRenderer
   {
      public function InventoryItemHint()
      {
         super();
         // The 0.21 tooltip starts inside its symbol's origin. Normalize
         // the art itself so scaling a taller card keeps the same padding.
         var paper:DisplayObject = background.getChildAt(0);
         var bounds:Rectangle = paper.getBounds(background);
         paper.x -= bounds.left;
         paper.y -= bounds.top;
         // A tall tooltip often overlaps another item's numbers or stars.
         // Keep the original edge and texture on a solid inner surface.
         background.graphics.beginFill(0x121414);
         background.graphics.drawRect(1,1,bounds.width-2,bounds.height-2);
         background.graphics.endFill();
         configure(defaultModifiersList,"SrvModifierLabeledRendererDefault");
         configure(modifiersList,"SrvModifierLabeledRenderer");
         configure(criticalModifiersList,"SrvModifierLabeledRenderer");

         // Put both captions inside the frame. The item name gets a full
         // line below them, independent of the localized level label.
         caption(textFieldStatus,14,140,"left");
         caption(textFieldItemLevel,154,82,"right");
         itemName.y = 21;
         manufacturerIcon.y = 23;
         itemAmmoName.y = 37;
         itemAmmoName.textField.styleSheet.setStyle("gray",{color:"#96a4a4"});
         itemAmmoName.textField.textColor = 0x96a4a4;
         textFieldDescription.textColor = 0xbccbcb;
      }

      private function configure(lines:ButtonBarDynam, renderer:String) : void
      {
         lines.autoSize = "none";
         lines.buttonWidth = 0;
         lines.direction = "vertical";
         lines.itemRendererName = renderer;
         lines.spacing = 0;
      }

      private function caption(field:TextField, left:int, span:int, alignment:String) : void
      {
         var format:TextFormat = field.defaultTextFormat;
         format.size = 16;
         format.align = alignment;
         format.color = 0xbccbcb;
         field.defaultTextFormat = format;
         field.x = left;
         field.y = 1;
         field.width = span;
         field.height = 22;
         field.multiline = field.wordWrap = false;
      }

      private var emblem:SetEmblem;
      private var summary:ArmourSummary;

      override public function linesAt(x:Number, y:Number) : Boolean
      {
         return super.linesAt(x,y) || (emblem != null && emblem.visible && emblem.hitTestPoint(x,y));
      }

      private function inspectSet(e:MouseEvent) : void
      {
         var set:ArmourSet = ArmourSet.of(_data.dictId);
         if(!set) return;
         dispatchEvent(new Event(LINES_POINTED));
         emblem.display(true,23);
         summary = new ArmourSummary(new ArmourProgress(set,LocalPlayerProfile.wornPieces()));
         summary.x = int((background.width - ArmourSummary.WIDTH)/2);
         // The summary is a flyout. Its position does not move either card.
         summary.y = int(background.height);
         if(stage && localToGlobal(new flash.geom.Point(0,summary.y + summary.height)).y > stage.stageHeight)
            summary.y = Math.max(26,int(background.height - summary.height));
         addChild(summary);
      }

      private function leaveSet(e:MouseEvent) : void
      {
         if(summary) removeChild(summary);
         summary = null;
         if(emblem.visible) emblem.display(false,23);
         dispatchEvent(new Event(LINES_LEFT));
      }

      override public function set data(value:Object) : void
      {
         if(summary) removeChild(summary);
         summary = null;
         super.data = value;
         var set:ArmourSet = value is ItemData ? ArmourSet.of(value.dictId) : null;
         if(emblem == null && set != null)
         {
            emblem = new SetEmblem();
            emblem.x = 130;
            emblem.y = 1;
            emblem.addEventListener(MouseEvent.ROLL_OVER,inspectSet);
            emblem.addEventListener(MouseEvent.ROLL_OUT,leaveSet);
            addChild(emblem);
         }
         if(emblem)
         {
            emblem.visible = set != null;
            if(set) emblem.display(false,23);
         }
         if(!value) return;
         // Keep the shared layout's measurement clips. Warning popups also
         // borrow a fresh skin, so only change the surface on actual cards.
         topBlackContainer.visible = bottomBackContainer.visible = false;
         propsBottomLine.visible = false;
         defaultModfiersBack.alpha = 0;
         itemName.textField.textColor = 0xe7d6c5;
         if(itemAmmoName.visible && !itemAmmoName.text) itemAmmoName.visible = false;
      }
   }
}

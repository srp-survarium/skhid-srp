package survarium.upgrade
{
   import flash.text.TextField;
   import flash.text.TextFormat;

   // An empty slot uses the same inset and hover art as the inventory.
   // Keep the masks, positioning handles and animations for fitted artwork.
   public class AppearanceSlot extends UpgradeSlot
   {
      private const plate:RoomInset = new RoomInset();
      private const glow:PerkHighlight = new PerkHighlight();
      private const caption:TextField = new TextField();
      private const addMark:TextField = new TextField();

      public function AppearanceSlot()
      {
         super();
         // The live slot's centre is 37. Use the complete inventory tile
         // around that centre, including its original thin metal edge.
         plate.x = glow.x = -52;
         plate.y = glow.y = 4;
         addChildAt(plate,0);
         addChildAt(glow,1);
         textFieldLabel.visible = false;
         for each(var field:TextField in [caption,addMark])
         {
            field.embedFonts = true;
            field.mouseEnabled = field.selectable = false;
            field.x = -46;
            field.width = 166;
            field.height = 48;
            addChild(field);
         }
         addMark.defaultTextFormat = new TextFormat("Calibri",40,0xffd18a,true,null,null,null,null,"center");
         addMark.y = 22;
         addMark.text = "+";
         caption.defaultTextFormat = new TextFormat("Calibri",17,0xe7e2da,true,null,null,null,null,"center");
         caption.multiline = caption.wordWrap = true;
         caption.y = 72;
      }

      override protected function updateSlot() : void
      {
         super.updateSlot();
         caption.text = _label;
         plate.visible = caption.visible = addMark.visible = !_data;
         border.visible = patternMC.visible = Boolean(_data);
         graphics.clear();
         if(!_data)
         {
            graphics.beginFill(0,0);
            graphics.drawRect(plate.x,plate.y,plate.width,plate.height);
            graphics.endFill();
         }
      }

      override protected function draw() : void
      {
         super.draw();
         mouseChildren = Boolean(_data);
         buttonMode = enabled && !_data;
         glow.visible = !_data && enabled && (_state == "over" || highlighted);
         addMark.visible = enabled && !_data;
         caption.textColor = glow.visible ? 0xffd18a : 0xe7e2da;
      }
   }
}

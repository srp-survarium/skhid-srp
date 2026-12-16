package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // Placement belongs to the weapon. Only this strip appears below the model.
   public class SecondSightPanel extends Sprite
   {
      public static const WIDTH:int = 896;
      public static const HEIGHT:int = 56;
      public var sideButtons:Array = [];
      public var sideLabel:TextField;
      public var hint:TextField;

      public function SecondSightPanel()
      {
         super();
         visible = false;
         graphics.beginFill(0x344047);
         graphics.drawRect(0,0,WIDTH,HEIGHT);
         graphics.endFill();
         graphics.beginFill(0x090F14);
         graphics.drawRect(2,2,WIDTH - 4,HEIGHT - 4);
         graphics.endFill();
         sideLabel = SightButton.field(this,"sideLabel",8,12,142);
         hint = SightButton.field(this,"secondSightHint",396,12,482);
         for each(var side:int in SightPlace.SIDES)
         {
            var button:SightButton = new SightButton(111,38);
            button.name = "sideButton" + side;
            button.x = 156 + side * 113;
            button.y = 8;
            addChild(button);
            sideButtons[side] = button;
         }
      }

      public function show(side:int, sides:int) : void
      {
         visible = true;
         SightButton.fit(sideLabel,LocalizationData.getName("st_srp_second_sight"),0xDCE2E4,20);
         SightButton.fit(hint,LocalizationData.getName("st_srp_reticle_switch"),0xB4C0C7,19,"right");
         for each(var index:int in SightPlace.SIDES)
         {
            var button:SightButton = sideButtons[index];
            button.chosen = index == side;
            button.enabled = (sides & SightPlace.bit(index)) != 0;
            button.text = LocalizationData.getName(SightPlace.labelKey(index));
         }
      }
   }
}

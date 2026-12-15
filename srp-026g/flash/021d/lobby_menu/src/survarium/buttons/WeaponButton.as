package survarium.buttons
{
   import scaleform.clik.controls.ToolTip;
   import survarium.data.LocalizationData;
   
   public class WeaponButton extends ToolTip
   {
      
      public function WeaponButton()
      {
         super();
         _tooltipRenderer = SrvProfileTipRendererStyled;
         stop();
         LocalizationData.addCallback(this.onLocal,"one_handed");
      }
      
      protected function onLocal(param1:String = "") : void
      {
         this.updateData();
      }
      
      protected function updateData() : void
      {
         tipData = {"name":LocalizationData.getName(currentFrame == 1 ? "one_handed" : "two_handed")};
      }
   }
}


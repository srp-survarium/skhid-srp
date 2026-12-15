package
{
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.controls.StatusPanel;
   
   public dynamic class SrvStatusPanel extends StatusPanel
   {
      
      public var tx:TextField;
      
      public var txF:TextFormat;
      
      public function SrvStatusPanel()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         this.tx = txGeneric;
         this.txF = this.tx.getTextFormat(0,1);
         this.tx.autoSize = TextFieldAutoSize.LEFT;
         this.tx.defaultTextFormat = this.txF;
         this.tx = txPremium;
         this.txF = this.tx.getTextFormat(0,1);
         this.tx.autoSize = TextFieldAutoSize.LEFT;
         this.tx.defaultTextFormat = this.txF;
         icon_premium.gotoAndStop(2);
         hintButtonG.tooltipRendererName = "SrvProfileTipRenderer";
         hintButtonP.tooltipRendererName = "SrvProfileTipRenderer";
      }
   }
}


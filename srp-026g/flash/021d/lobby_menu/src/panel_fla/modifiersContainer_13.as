package panel_fla
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import scaleform.clik.controls.Button;
   import survarium.messages.WorkshopPaper;

   public dynamic class modifiersContainer_13 extends MovieClip
   {
      public static const SPAN:int = 238;
      public var camoSlot:SrvModifierRendererSk;
      public var decalSlot:SrvModifierRendererDecalSk;
      public var decalSlot1:SrvModifierRendererDecalSk;
      public var decalSlot2:SrvModifierRendererDecalSk;
      public var background:MovieClip;
      public var textField:TextField;
      public var btnCancel:Button;
      public var dismiss:Button;

      public function modifiersContainer_13()
      {
         super();
         background = new WorkshopPaper(SPAN,572);
         addChildAt(background,0);
         WorkshopPaper.heading(textField,126,19);
         var format:TextFormat = textField.defaultTextFormat;
         format.align = "center";
         textField.defaultTextFormat = format;
         btnCancel.width = 136;
         dismiss = new ButtonCloseWindow2();
         dismiss.x = SPAN - 46;
         dismiss.y = 3;
         dismiss.focusable = false;
         addChild(dismiss);
      }
   }
}

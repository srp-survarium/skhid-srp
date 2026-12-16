package
{
   import flash.text.TextFormat;
   import flash.filters.DropShadowFilter;
   import survarium.buttons.TabTextButton;

   public dynamic class SrvInventoryTabButton extends TabTextButton
   {

      public function SrvInventoryTabButton()
      {
         super();
         addFrameScript(0,this.frame1,9,this.frame10,19,this.frame20,29,this.frame30,39,this.frame40,49,this.frame50,59,this.frame60,60,this.frame61,69,this.frame70,79,this.frame80,80,this.frame81,89,this.frame90,99,this.frame100,109,this.frame110,119,this.frame120);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!textField) return;
         var format:TextFormat = textField.defaultTextFormat;
         format.size = 15;
         format.align = "center";
         format.color = !enabled ? 0x555555 : selected ? 0xffe6ca :
            (state == "over" || state == "down") ? 0xcca782 : 0x88908e;
         textField.filters = [new DropShadowFilter(1,90,0,.8,2,2)];
         textField.width = 171;
         textField.height = 28;
         textField.defaultTextFormat = format;
         textField.setTextFormat(format);
         textField.y = Math.round((46 - textField.textHeight) / 2) - 2;
      }

      internal function frame1() : *
      {
      }

      internal function frame10() : *
      {
         stop();
      }

      internal function frame20() : *
      {
         stop();
      }

      internal function frame30() : *
      {
         stop();
      }

      internal function frame40() : *
      {
         stop();
      }

      internal function frame50() : *
      {
         stop();
      }

      internal function frame60() : *
      {
         stop();
      }

      internal function frame61() : *
      {
      }

      internal function frame70() : *
      {
         stop();
      }

      internal function frame80() : *
      {
         stop();
      }

      internal function frame81() : *
      {
         stop();
      }

      internal function frame90() : *
      {
         stop();
      }

      internal function frame100() : *
      {
         stop();
      }

      internal function frame110() : *
      {
         stop();
      }

      internal function frame120() : *
      {
         stop();
      }
   }
}
